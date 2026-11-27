from __future__ import annotations

import json

import keyring

SERVICE = "PolestarTray"
ACCOUNT = "polestar-id"


class Credentials:
    def load(self) -> tuple[str, str] | None:
        raw = keyring.get_password(SERVICE, ACCOUNT)
        if raw is None:
            return None
        data = json.loads(raw)
        return data["email"], data["password"]

    def save(self, email: str, password: str) -> None:
        keyring.set_password(SERVICE, ACCOUNT, json.dumps({"email": email, "password": password}))

    def clear(self) -> None:
        if keyring.get_password(SERVICE, ACCOUNT) is not None:
            keyring.delete_password(SERVICE, ACCOUNT)
