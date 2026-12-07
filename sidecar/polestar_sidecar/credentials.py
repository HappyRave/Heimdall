from __future__ import annotations

import json
import logging

import keyring
from keyring.errors import PasswordDeleteError

log = logging.getLogger(__name__)

SERVICE = "Heimdall"
ACCOUNT = "polestar-id"


def forget(account: str) -> None:
    """Removes one of Heimdall's entries from the Windows credential store, if it is there."""
    try:
        keyring.delete_password(SERVICE, account)
    except PasswordDeleteError:
        pass


class Credentials:
    def load(self) -> tuple[str, str] | None:
        raw = keyring.get_password(SERVICE, ACCOUNT)
        if raw is None:
            return None
        try:
            data = json.loads(raw)
            return data["email"], data["password"]
        except (ValueError, KeyError, TypeError) as e:
            # Unreadable for good: forget it, so the app asks for a new login instead of retrying.
            log.error("Saved login is unreadable, forgetting it: %s", type(e).__name__)
            self.clear()
            return None

    def save(self, email: str, password: str) -> None:
        keyring.set_password(SERVICE, ACCOUNT, json.dumps({"email": email, "password": password}))

    def clear(self) -> None:
        forget(ACCOUNT)
