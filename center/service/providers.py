from base64 import urlsafe_b64encode
from hashlib import sha256
from urllib.parse import urlencode

import httpx

from config.settings import settings
from core.errors import Problem
from schema.identity import AccessToken, Profile, Provider

LINUX_DO = "https://connect.linux.do"
GITHUB = "https://github.com/login/oauth"


def enabled():
    return {"linuxdo": bool(settings.linuxdo_client_id), "github": bool(settings.github_client_id)}


def redirect_uri(provider: Provider):
    if not enabled().get(provider):
        raise Problem(404, "设备中心未启用此登录方式")
    callback = "github/callback" if provider == "github" else "callback"
    return f"{settings.public_url}v1/oauth/{callback}"


def authorization_url(provider: Provider, state: str, binding: str):
    params = {"response_type": "code", "redirect_uri": redirect_uri(provider), "state": state}
    if provider == "github":
        endpoint = f"{GITHUB}/authorize"
        challenge = urlsafe_b64encode(sha256(binding.encode()).digest()).rstrip(b"=").decode()
        params.update(
            client_id=settings.github_client_id,
            code_challenge=challenge,
            code_challenge_method="S256",
            scope="",
        )
    else:
        endpoint = f"{LINUX_DO}/oauth2/authorize"
        params["client_id"] = settings.linuxdo_client_id
    return f"{endpoint}?{urlencode(params)}"


def exchange(provider: Provider, code: str, binding: str):
    redirect = redirect_uri(provider)
    auth = None
    data = {"grant_type": "authorization_code", "code": code, "redirect_uri": redirect}
    if provider == "github":
        token_url = f"{GITHUB}/access_token"
        profile_url = "https://api.github.com/user"
        data.update(
            client_id=settings.github_client_id,
            client_secret=settings.github_client_secret.get_secret_value(),
            code_verifier=binding,
        )
    else:
        token_url = f"{LINUX_DO}/oauth2/token"
        profile_url = f"{LINUX_DO}/api/user"
        auth = (settings.linuxdo_client_id, settings.linuxdo_client_secret.get_secret_value())
    try:
        with httpx.Client(timeout=8, follow_redirects=False) as client:
            token = client.post(
                token_url, auth=auth, data=data, headers={"Accept": "application/json"}
            ).raise_for_status()
            access = AccessToken.model_validate_json(token.content)
            user = client.get(
                profile_url,
                headers={
                    "User-Agent": "RuxHop",
                    "Accept": "application/json",
                    "Authorization": "Bearer " + access.access_token.get_secret_value(),
                },
            ).raise_for_status()
            info = user.json()
            if provider == "github" and isinstance(info, dict):
                info["active"] = True
            profile = Profile.model_validate(info)
    except (httpx.HTTPError, ValueError, httpx.InvalidURL):
        raise Problem(502, "第三方登录失败，请重试") from None
    if not profile.active:
        raise Problem(403, "第三方账号不可用")
    return f"{provider}:{profile.id}", profile.handle(provider)
