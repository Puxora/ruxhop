from datetime import datetime
from hashlib import sha256
from secrets import token_hex

from argon2 import PasswordHasher
from argon2.exceptions import VerificationError
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

hasher = PasswordHasher()
dummy = hasher.hash(token_hex(32))


def now():
    return int(datetime.now().timestamp())


def check_password(encoded, password):
    try:
        return hasher.verify(encoded or dummy, password) and bool(encoded)
    except VerificationError:
        return False


def digest(token):
    return sha256(token.encode()).hexdigest()


def verify(packet, path):
    key = Ed25519PublicKey.from_public_bytes(bytes.fromhex(packet.id))
    try:
        key.verify(
            bytes.fromhex(packet.signature),
            f"Relayleaf/center/1\0{path}\0{packet.body}".encode(),
        )
        return True
    except InvalidSignature:
        return False
