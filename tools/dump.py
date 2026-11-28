import asyncio
import getpass
from pathlib import Path

from polestar_api import PolestarApi
from polestar_api import grpc as grpc_call
from polestar_api.codec import decode

OUT = Path(__file__).parent.parent / "dump" / "sensors.txt"
PRIVATE = ("Location", "ChargeLocation")
READS = [
    "get_battery", "get_exterior", "get_climate", "get_dashboard", "get_connectivity", "get_odometer",
    "get_target_soc", "get_amp_limit", "get_charge_timer", "get_health", "get_availability", "get_weather",
    "get_mycars", "get_software_info", "get_ota_schedule", "get_climate_timers", "get_climate_timer_settings",
    "get_precleaning", "get_location", "get_parked_location", "get_charge_locations",
]

raw_calls: list[tuple[str, bytes]] = []
real_unary = grpc_call.unary_unary
real_stream = grpc_call.unary_stream


async def spy(channel, method, request_data, **kwargs):
    data = await real_unary(channel, method, request_data, **kwargs)
    raw_calls.append((method, data))
    return data


# The charge limit, amp limit, charge timer and other "chronos" reads come back as streams.
async def spy_stream(channel, method, request_data, **kwargs):
    async for data in real_stream(channel, method, request_data, **kwargs):
        raw_calls.append((method, data))
        yield data


grpc_call.unary_unary = spy
grpc_call.unary_stream = spy_stream


def tree(data: bytes, depth: int = 0) -> list[str]:
    pad = "  " * depth
    lines = []
    for field, value in decode(data).items():
        for v in value if isinstance(value, list) else [value]:
            if isinstance(v, bytes):
                text = v.decode("utf-8", errors="strict") if v and all(32 <= c < 127 for c in v) else None
                if text is not None:
                    lines.append(f"{pad}{field}: '{text}'")
                    continue
                try:
                    lines.append(f"{pad}{field}:")
                    lines.extend(tree(v, depth + 1))
                except Exception:
                    lines[-1] = f"{pad}{field}: 0x{v.hex()}"
            else:
                lines.append(f"{pad}{field}: {v}")
    return lines


async def main() -> None:
    email = input("Polestar ID email: ").strip()
    password = getpass.getpass("Polestar ID password (hidden): ")
    out: list[str] = []

    async with PolestarApi(email=email, password=password) as api:
        car = (await api.get_vehicles())[0]
        vin = car.vin

        out.append("==== Parsed by the client")
        for name in READS:
            try:
                value = await getattr(car, name)()
                if name in ("get_location", "get_parked_location", "get_charge_locations"):
                    value = f"<present: {type(value).__name__}, hidden for privacy>"
                out.append(f"{name}: {value}")
            except Exception as e:
                out.append(f"{name}: ERROR {type(e).__name__}: {e}")

        out.append("\n==== Raw responses (every field, including ones the client doesn't name)")
        for method, data in raw_calls:
            out.append(f"\n-- {method}")
            if any(p in method for p in PRIVATE):
                out.append("<hidden for privacy>")
                continue
            try:
                out.extend(tree(data))
            except Exception as e:
                out.append(f"undecodable ({e}): 0x{data.hex()}")

    text = "\n".join(out).replace(vin, "<VIN>")
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(text, encoding="utf-8")
    print(f"Wrote {len(raw_calls)} responses to {OUT}")


asyncio.run(main())
