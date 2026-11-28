import asyncio
import logging
import sys

from .car_service import CarService
from .credentials import Credentials
from .server import Server
from .token_store import KeyringTokenStore


async def main() -> None:
    server = Server()
    server.service = CarService(Credentials(), KeyringTokenStore(), server.emit)
    await server.run()


# All three pipes are UTF-8, so a street name with an accent can't trip up the app reading them.
sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8", errors="replace")
logging.basicConfig(stream=sys.stderr, level=logging.INFO, format="%(levelname)s %(name)s: %(message)s")
# httpx logs full URLs at INFO, and the login URLs carry OAuth codes.
logging.getLogger("httpx").setLevel(logging.WARNING)
asyncio.run(main())
