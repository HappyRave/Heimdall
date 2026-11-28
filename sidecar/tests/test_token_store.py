import keyring
import pytest
from polestar_api.auth import TokenData

from polestar_sidecar import token_store
from polestar_sidecar.token_store import KeyringTokenStore


@pytest.fixture
def vault(monkeypatch):
    saved = {}
    monkeypatch.setattr(keyring, "get_password", lambda s, a: saved.get((s, a)))
    monkeypatch.setattr(keyring, "set_password", lambda s, a, p: saved.__setitem__((s, a), p))
    monkeypatch.setattr(keyring, "delete_password", lambda s, a: saved.pop((s, a)))
    return saved


async def test_keeps_only_the_refresh_token_and_loads_it_expired(vault):
    store = KeyringTokenStore()
    assert await store.load() is None
    await store.save(TokenData(access_token="a" * 3000, refresh_token="r1", expires_in=300))
    assert list(vault.values()) == ["r1"]
    loaded = await store.load()
    assert loaded.refresh_token == "r1" and loaded.is_expired


async def test_clear_forgets_it(vault):
    store = KeyringTokenStore()
    await store.save(TokenData(access_token="a", refresh_token="r1"))
    store.clear()
    store.clear()
    assert await store.load() is None


async def test_a_failed_save_is_logged_not_raised(vault, monkeypatch, caplog):
    def refuse(*_):
        raise keyring.errors.PasswordSetError("too big")

    monkeypatch.setattr(keyring, "set_password", refuse)
    await KeyringTokenStore().save(TokenData(access_token="a", refresh_token="r1"))
    assert "Can't save the login token" in caplog.text
    assert token_store.ACCOUNT not in str(vault)
