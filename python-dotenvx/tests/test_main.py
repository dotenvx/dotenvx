import json
import os

import pytest

from dotenvx import dotenv_values, load_dotenv, load_dotenvx

PRIVATE_KEY = (
    "a4547dcd9d3429615a3649bb79e87edb62ee6a74b007075e9141ae44f5fb412c"
)
PUBLIC_KEY = (
    "03da6adce70a0e5b1b518357e8b5ecc9d85e79284908b4a87ed0c9974bcae60fa4"
)
ENCRYPTED_WORLD = (
    "encrypted:BE9Y7LKANx77X1pv1HnEoil93fPa5c9rpL/1ps48uaRT9zM8VR6mHx9y"
    "M+HktKdsPGIZELuZ7rr2mn1gScsmWitppAgE/1lVprNYBCqiYeaTcKXjDUXU5"
    "LfsEsflnAsDhT/kWG1l"
)


@pytest.fixture(autouse=True)
def restore_environment():
    previous = dict(os.environ)
    yield
    os.environ.clear()
    os.environ.update(previous)


def test_load_dotenv_respects_override(tmp_path, monkeypatch):
    path = tmp_path / ".env"
    path.write_text("EXISTING=file\nADDED=value\n", encoding="utf-8")
    monkeypatch.setenv("EXISTING", "environment")
    monkeypatch.delenv("ADDED", raising=False)

    assert load_dotenv(path) is True
    assert os.environ["EXISTING"] == "environment"
    assert os.environ["ADDED"] == "value"

    assert load_dotenv(path, override=True) is True
    assert os.environ["EXISTING"] == "file"


def test_load_dotenvx_returns_values(tmp_path, monkeypatch):
    path = tmp_path / ".env"
    path.write_text("HELLO=world\n", encoding="utf-8")
    monkeypatch.delenv("HELLO", raising=False)

    assert load_dotenvx(path) == {"HELLO": "world"}
    assert os.environ["HELLO"] == "world"


@pytest.mark.parametrize("explicit_path", [False, True], ids=["discovered", "absolute"])
def test_load_dotenv_decrypts_with_neighboring_key_file(
    tmp_path, monkeypatch, capsys, explicit_path
):
    monkeypatch.chdir(tmp_path)
    env_path = tmp_path / ".env"
    env_path.write_text(
        f"DOTENV_PUBLIC_KEY={PUBLIC_KEY}\nSECRET={ENCRYPTED_WORLD}\n",
        encoding="utf-8",
    )
    (tmp_path / ".env.keys").write_text(
        f"DOTENV_PRIVATE_KEY={PRIVATE_KEY}\n",
        encoding="utf-8",
    )
    monkeypatch.delenv("SECRET", raising=False)
    monkeypatch.delenv("DOTENV_PRIVATE_KEY", raising=False)
    monkeypatch.delenv("DOTENV_PUBLIC_KEY", raising=False)

    assert load_dotenv(env_path if explicit_path else None) is True
    assert os.environ["SECRET"] == "World"
    assert "injected env (2) from .env" in capsys.readouterr().err


def test_load_dotenv_decrypts_with_process_environment_only(tmp_path, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    env_path = tmp_path / ".env"
    env_path.write_text(
        f"DOTENV_PUBLIC_KEY={PUBLIC_KEY}\nSECRET={ENCRYPTED_WORLD}\n",
        encoding="utf-8",
    )
    monkeypatch.setenv("DOTENV_PRIVATE_KEY", PRIVATE_KEY)
    monkeypatch.delenv("SECRET", raising=False)

    assert not (tmp_path / ".env.keys").exists()
    assert load_dotenv(env_path) is True
    assert os.environ["SECRET"] == "World"
    assert "injected env (2) from .env" in capsys.readouterr().err


def test_explicit_strictness_raises_before_mutating_environment(tmp_path, monkeypatch):
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("LL_VALUE", raising=False)
    (tmp_path / ".env").write_text("LL_VALUE=not-loaded\nLL_PORT=invalid\n")
    (tmp_path / "Dotenv.toml").write_text('env."LL_PORT" = { type = "port" }')
    with pytest.raises(RuntimeError, match="INVALID_ENV"):
        load_dotenv(strict=True)
    assert "LL_VALUE" not in os.environ


def test_mlkem_envelopes_use_shared_loader(tmp_path, monkeypatch):
    from pathlib import Path
    vector = json.loads((Path(__file__).resolve().parent / "fixtures/mlkem768.json").read_text())
    monkeypatch.chdir(tmp_path)
    monkeypatch.delenv("HELLO", raising=False)
    monkeypatch.delenv("DOTENV_PRIVATE_KEY", raising=False)
    (tmp_path / ".env").write_text(f'DOTENV_PUBLIC_KEY="{vector["publicKey"]}"\nHELLO="{vector["ciphertext"]}"\n')
    (tmp_path / ".env.keys").write_text(f'DOTENV_PRIVATE_KEY={vector["privateKey"]}\n')
    assert dotenv_values(tmp_path / ".env")["HELLO"] == vector["plaintext"]
