import asyncio
import getpass

from polestar_api import PolestarApi


def ask(question: str) -> bool:
    return input(f"{question} [y/N] ").strip().lower() == "y"


def status(response) -> str:
    r = response.response
    return "no response envelope" if r is None else f"{r.status.name} {r.message}".strip()


async def main() -> None:
    email = input("Polestar ID email: ").strip()
    password = getpass.getpass("Polestar ID password (hidden): ")

    async with PolestarApi(email=email, password=password) as api:
        cars = await api.get_vehicles()
        if not cars:
            raise SystemExit("No vehicles on this account.")
        for c in cars:
            print(f"Vehicle: {c.model_name} {c.model_year} (VIN ...{c.vin[-4:]})")
        car = cars[0]

        print("\n-- Read --")
        b = await car.get_battery()
        if b is None:
            print("Battery: unavailable")
        else:
            print(f"Battery:  {b.charge_level}%  {b.range_km} km")
            print(f"Charging: {b.charging_status.name}, plug {b.charger_connection_status.name}, type {b.charging_type.name}")
            print(f"Power:    {b.power_watts} W  {b.current_amps} A  {b.voltage_volts} V, {b.time_to_full} min to full")
            print(f"As of:    {b.timestamp}")
        ext = await car.get_exterior()
        print(f"Locked:   {None if ext is None else ext.is_locked}")
        print(f"Climate:  {await car.get_climate()}")

        print("\n-- Commands --")
        if ask("Start climate (21 C)?"):
            print(f"start_climate -> {status(await car.start_climate(temperature=21.0))}")
            await asyncio.sleep(20)
            print(f"Climate now: {await car.get_climate()}")
            if ask("Stop climate?"):
                print(f"stop_climate -> {status(await car.stop_climate())}")

        if ask("Test unlock, then lock again right after?"):
            print(f"unlock -> {status(await car.unlock())}")
            await asyncio.sleep(10)
            print(f"lock   -> {status(await car.lock())}")
            await asyncio.sleep(10)
            ext = await car.get_exterior()
            print(f"Locked:   {None if ext is None else ext.is_locked}")


asyncio.run(main())
