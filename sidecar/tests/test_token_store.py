import keyring
import pytest
from keyring.errors import PasswordDeleteError
from polestar_api.auth import TokenData

from polestar_sidecar import credentials, token_store
from polestar_sidecar.credentials import Credentials
from polestar_sidecar.token_store import KeyringTokenStore


@pytest.fixture
def vault(monkeypatch):
    saved = {}

    def delete(s, a):
        if saved.pop((s, a), None) is None:
            raise PasswordDeleteError("Password not found")

    monkeypatch.setattr(keyring, "get_password", lambda s, a: saved.get((s, a)))
    monkeypatch.setattr(keyring, "set_password", lambda s, a, p: saved.__setitem__((s, a), p))
    monkeypatch.setattr(keyring, "delete_password", delete)
    return saved


def test_credentials_round_trip_and_clear(vault):
    c = Credentials()
    c.save("me@example.com", "pw")
    assert c.load() == ("me@example.com", "pw")
    c.clear()
    c.clear()
    assert c.load() is None


@pytest.mark.parametrize("blob", ["{not json", '{"email": "me@example.com"}', "[1, 2]"])
def test_an_unreadable_saved_login_is_forgotten(vault, caplog, blob):
    vault[(credentials.SERVICE, credentials.ACCOUNT)] = blob
    assert Credentials().load() is None
    assert vault == {}
    assert "unreadable" in caplog.text and blob not in caplog.text


async def test_keeps_only_the_refresh_token_and_loads_it_expired(vault):
    store = KeyringTokenStore()
    assert await store.load() is None
    await store.save(TokenData(access_token="a" * 3000, refresh_token="r1", expires_in=300))
    assert list(vault.values()) == ["r1"]
    loaded = await store.load()
    assert loaded.refresh_token == "r1" and loaded.is_expired


async def test_tokens_without_a_refresh_token_keep_the_saved_one(vault):
    store = KeyringTokenStore()
    await store.save(TokenData(access_token="a", refresh_token="r1"))
    await store.save(TokenData(access_token="b", refresh_token=None))
    assert list(vault.values()) == ["r1"]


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
