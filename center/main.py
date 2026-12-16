import sys
from contextlib import asynccontextmanager

from fastapi import FastAPI
from fastapi.exceptions import RequestValidationError
from fastapi.staticfiles import StaticFiles
from loguru import logger
from starlette.exceptions import HTTPException

from api.identity import router as identity_router
from api.pool import router as pool_router
from api.routes import router
from config.settings import settings
from core.errors import Problem, expected, http_error, invalid, unexpected
from core.limits import RequestLimits
from repository.directory import initialize

logger.remove()
logger.add(sys.stderr, diagnose=False, backtrace=False)


@asynccontextmanager
async def lifespan(app):
    initialize()
    yield


app = FastAPI(
    lifespan=lifespan,
    docs_url=None,
    redoc_url=None,
    openapi_url=None,
    redirect_slashes=False,
)
app.add_middleware(RequestLimits)
app.add_exception_handler(Problem, expected)
app.add_exception_handler(RequestValidationError, invalid)
app.add_exception_handler(HTTPException, http_error)
app.add_exception_handler(Exception, unexpected)
app.include_router(router)
app.include_router(pool_router)
app.include_router(identity_router)
if settings.static_dir.is_dir():
    app.mount("/", StaticFiles(directory=settings.static_dir, html=True))
