import base64
import json
import re

from core.errors import Problem


def guest_ticket(value, owner):
    prefix = "ruxhop:1:"
    try:
        if not value.startswith(prefix):
            raise ValueError
        encoded = value[len(prefix):]
        data = json.loads(base64.b64decode(
            encoded + "=" * (-len(encoded) % 4), altchars=b"-_", validate=True,
        ))
        if not isinstance(data, dict) or data.get("owner") != owner:
            raise ValueError
        nonce = data.get("nonce")
        if not isinstance(nonce, str) or not re.fullmatch(r"[0-9a-f]{48}", nonce):
            raise ValueError
    except (ValueError, TypeError):
        raise Problem(422, "访客邀请无效") from None
    payload = json.dumps({"owner": owner, "nonce": nonce, "hints": []}, separators=(",", ":"))
    return prefix + base64.urlsafe_b64encode(payload.encode()).decode().rstrip("=")
