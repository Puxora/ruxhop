from pydantic import TypeAdapter, ValidationError

from config.settings import settings
from repository.directory import has_active_device
from schema.requests import Key
from utils.security import now

endpoint = TypeAdapter(Key)


def admit_device(endpoint_id: str | None) -> bool:
    if not settings.bundled_relay:
        return False
    try:
        key = endpoint.validate_python(endpoint_id)
    except ValidationError:
        return False
    return has_active_device(key, now())
