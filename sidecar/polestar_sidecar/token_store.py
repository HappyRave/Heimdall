from __future__ import annotations

import logging

import keyring
from polestar_api.auth import TokenData

from .credentials import SERVICE

log = logging.getLogger(__name__)

ACCOUNT = "polestar-refresh-token"


class KeyringTokenStore:
    """The login's refresh token, kept in the Windows credential store so a restart doesn't need
    a full password login.

    Only the refresh token is kept: Windows caps a stored credential at 2560 bytes, and a fresh
    access token is fetched with it on every start anyway.
    """

    async def load(self) -> TokenData | None:
        token = keyring.get_password(SERVICE, ACCOUNT)
        # Expired on purpose, so the library refreshes it before first use.
        return None if token is None else TokenData(access_token="", refresh_token=token, expires_in=1, obtained_at=0)

    async def save(self, tokens: TokenData) -> None:
        if tokens.refresh_token is None:
            return
        try:
            keyring.set_password(SERVICE, ACCOUNT, tokens.refresh_token)
        except Exception:
            # The session itself is fine; only the next start falls back to a password login.
            log.exception("Can't save the login token")

    def clear(self) -> None:
        if keyring.get_password(SERVICE, ACCOUNT) is not None:
            keyring.delete_password(SERVICE, ACCOUNT)
