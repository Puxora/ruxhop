from base64 import urlsafe_b64encode
from hashlib import sha256
from urllib.parse import urlencode

import httpx

from config.settings import settings
from core.errors import Problem
from schema.identity import AccessToken, GoogleProfile, Profile, Provider, display_handle

LINUX_DO = "https://connect.linux.do"
GITHUB = "https://github.com/login/oauth"
GOOGLE_AUTHORIZE = "https://accounts.google.com/o/oauth2/v2/auth"
GOOGLE_TOKEN = "https://oauth2.googleapis.com/token"
GOOGLE_USERINFO = "https://openidconnect.googleapis.com/v1/userinfo"


def enabled():
    return {
        "linuxdo": bool(settings.linuxdo_client_id),
        "github": bool(settings.github_client_id),
        "google": bool(settings.google_client_id),
    }


def redirect_uri(provider: Provider):
    if not enabled().get(provider):
        raise Problem(404, "设备中心未启用此登录方式")
    callback = "callback" if provider == "linuxdo" else f"{provider}/callback"
    return f"{settings.public_url}v1/oauth/{callback}"


def authorization_url(provider: Provider, state: str, binding: str):
    params = {"response_type": "code", "redirect_uri": redirect_uri(provider), "state": state}
    if provider in ("github", "google"):
        challenge = urlsafe_b64encode(sha256(binding.encode()).digest()).rstrip(b"=").decode()
        params.update(code_challenge=challenge, code_challenge_method="S256")
    if provider == "google":
        endpoint = GOOGLE_AUTHORIZE
        params.update(client_id=settings.google_client_id, scope="openid profile")
    elif provider == "github":
        endpoint = f"{GITHUB}/authorize"
        params.update(client_id=settings.github_client_id, scope="")
    else:
        endpoint = f"{LINUX_DO}/oauth2/authorize"
        params["client_id"] = settings.linuxdo_client_id
    return f"{endpoint}?{urlencode(params)}"


def google_identity(info):
    # Only trust UserInfo fetched with the token from this server's code exchange.
    # Names can change and email addresses are not account identifiers.
    profile = GoogleProfile.model_validate(info)
    subject = f"google:{profile.sub}"
    # Both identity tables store at most 96 characters. Keep the hash namespace
    # separate even if the provider supplies a subject containing a colon.
    if len(subject) > 96 or ":" in profile.sub:
        subject = "google:sha256:" + sha256(profile.sub.encode()).hexdigest()
    return subject, display_handle(profile.name)


def exchange(provider: Provider, code: str, binding: str):
    redirect = redirect_uri(provider)
    auth = None
    data = {"grant_type": "authorization_code", "code": code, "redirect_uri": redirect}
    if provider in ("github", "google"):
        if provider == "google":
            token_url, profile_url = GOOGLE_TOKEN, GOOGLE_USERINFO
            client_id, secret = settings.google_client_id, settings.google_client_secret
        else:
            token_url, profile_url = f"{GITHUB}/access_token", "https://api.github.com/user"
            client_id, secret = settings.github_client_id, settings.github_client_secret
        data.update(
            client_id=client_id, client_secret=secret.get_secret_value(), code_verifier=binding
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
            if provider == "google":
                return google_identity(info)
            if provider == "github" and isinstance(info, dict):
                info["active"] = True
            profile = Profile.model_validate(info)
    except (httpx.HTTPError, ValueError, httpx.InvalidURL):
        raise Problem(502, "第三方登录失败，请重试") from None
    if not profile.active:
        raise Problem(403, "第三方账号不可用")
    return f"{provider}:{profile.id}", profile.handle(provider)
