import asyncio
import logging
import sys

from .car_service import CarService
from .credentials import Credentials
from .server import Server


async def main() -> None:
    server = Server()
    server.service = CarService(Credentials(), server.emit)
    await server.run()


logging.basicConfig(stream=sys.stderr, level=logging.INFO, format="%(levelname)s %(name)s: %(message)s")
# httpx logs full URLs at INFO, and the login URLs carry OAuth codes.
logging.getLogger("httpx").setLevel(logging.WARNING)
sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")
asyncio.run(main())
