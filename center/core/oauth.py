from fastapi.responses import RedirectResponse

from constants.limits import QR_LIFETIME
from service.identity import COOKIE


def redirect(url, receipt):
    result = RedirectResponse(
        url,
        status_code=303,
        headers={"Cache-Control": "no-store", "Referrer-Policy": "no-referrer"},
    )
    if receipt:
        result.set_cookie(
            COOKIE, receipt, max_age=QR_LIFETIME, secure=True, httponly=True, samesite="lax"
        )
    else:
        result.delete_cookie(COOKIE, secure=True, httponly=True)
    return result
