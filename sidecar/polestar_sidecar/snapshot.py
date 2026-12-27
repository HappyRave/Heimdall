from __future__ import annotations

from polestar_api.models.availability import Availability, AvailabilityStatus, UnavailableReason, UsageMode
from polestar_api.models.battery import Battery, ChargerConnectionStatus, ChargingType
from polestar_api.models.charging import ChargeTimerResponse, TargetSocResponse
from polestar_api.models.climate import ClimatizationInfo, ClimatizationRunningStatus
from polestar_api.models.climatization import HeatingIntensity
from polestar_api.models.common import Location
from polestar_api.models.exterior import ExteriorStatus, LockStatus, OpenStatus
from polestar_api.models.health import (
    ExteriorLightWarning,
    Health,
    LowVoltageBatteryWarning,
    ServiceWarning,
    TyrePressureWarning,
)
from polestar_api.models.mycars import MyCarEntry
from polestar_api.models.odometer import OdometerStatus
from polestar_api.models.parking_climate_timer import ParkingClimateTimer

from .readings import Readings

RUNNING = {ClimatizationRunningStatus.ACTIVE, ClimatizationRunningStatus.ACTIVE_WITH_PRECLEANING, ClimatizationRunningStatus.HEATER_ACTIVE}
STARTING = {ClimatizationRunningStatus.START_ATTEMPT, ClimatizationRunningStatus.START_AFTER_DELAY}
HEAT_LEVEL = {HeatingIntensity.OFF: 0, HeatingIntensity.LEVEL1: 1, HeatingIntensity.LEVEL2: 2, HeatingIntensity.LEVEL3: 3}
SERVICE_SOON = {ServiceWarning.REGULAR_MAINTENANCE_ALMOST_TIME, ServiceWarning.ENGINE_HOURS_ALMOST_TIME, ServiceWarning.DISTANCE_DRIVEN_ALMOST_TIME}
POSITIONS = (("front_left", "Front left"), ("front_right", "Front right"), ("rear_left", "Rear left"), ("rear_right", "Rear right"))
FLUIDS = (("brake_fluid_level_warning", "Brake fluid"), ("engine_coolant_level_warning", "Coolant"), ("washer_fluid_level_warning", "Washer fluid"))
LIGHT_SUFFIX = "_warning"
# The fluid warning enums are separate types sharing these values.
UNREPORTED = 0
NO_WARNING = 1


def heat(level: HeatingIntensity | None) -> int | None:
    # None when the car doesn't report it, which is not the same as off.
    return HEAT_LEVEL.get(level)


def v12_ok(h: Health | None) -> bool | None:
    if h is None or h.low_voltage_battery_warning == LowVoltageBatteryWarning.UNSPECIFIED:
        return None
    return h.low_voltage_battery_warning != LowVoltageBatteryWarning.TOO_LOW


def usage(a: Availability | None) -> str | None:
    if a is None or a.usage_mode == UsageMode.UNSPECIFIED:
        return None
    return a.usage_mode.name.lower()


def battery(b: Battery | None, target: TargetSocResponse | None) -> dict | None:
    if b is None:
        return None
    return {
        "soc": round(b.charge_level),
        "range_km": b.range_km,
        "charging": b.charging_status.name.lower(),
        "plugged": b.charger_connection_status == ChargerConnectionStatus.CONNECTED,
        "type": b.charging_type.name if b.charging_type in (ChargingType.AC, ChargingType.DC) else None,
        "power_kw": round(b.power_watts / 1000, 1),
        "amps": b.current_amps,
        "volts": b.voltage_volts,
        "minutes_to_target": b.time_to_target or b.time_to_full,
        # An unanswered read comes back as 0, never a real limit.
        "target": None if target is None else target.target_level or None,
        "avg_use": b.avg_consumption,
        "updated": None if b.timestamp is None else b.timestamp.seconds,
    }


def climate(c: ClimatizationInfo | None) -> dict | None:
    if c is None:
        return None
    return {
        "running": c.running_status in RUNNING,
        "starting": c.running_status in STARTING,
        "minutes_left": c.time_remaining,
        "target_c": c.target_temperature_celsius,
        "cabin_c": c.current_temperature_celsius,
        "seats": {
            "fl": heat(c.front_left_seat),
            "fr": heat(c.front_right_seat),
            "rl": heat(c.rear_left_seat),
            "rr": heat(c.rear_right_seat),
        },
        "wheel": heat(c.steering_wheel),
    }


def _is_open(status: OpenStatus | None) -> bool:
    return status in (OpenStatus.OPEN, OpenStatus.AJAR)


def _open_state(part) -> bool | None:
    """Whether a door, window or lid is open; None when the car doesn't report it."""
    if part is None or part.open_status == OpenStatus.UNSPECIFIED:
        return None
    return _is_open(part.open_status)


def _side(group) -> dict:
    return {k: _open_state(getattr(group, k, None)) for k, _ in POSITIONS}


def windows_closed(e: ExteriorStatus | None) -> bool | None:
    states = _side(None if e is None else e.windows).values()
    if any(states):
        return False
    return None if None in states else True


def openings(e: ExteriorStatus | None) -> list[str] | None:
    """What is open; None when nothing is known to be, but a door or window isn't reported."""
    if e is None:
        return None
    found = []
    for key, label in POSITIONS:
        door = getattr(e.doors, key) if e.doors else None
        if door is not None and _is_open(door.open_status):
            found.append(f"{label} door")
        window = getattr(e.windows, key) if e.windows else None
        if window is not None and _is_open(window.open_status):
            found.append(f"{label} window")
    if e.hood and e.hood.status and _is_open(e.hood.status.open_status):
        found.append("Hood")
    if e.tailgate and e.tailgate.status and _is_open(e.tailgate.status.open_status):
        found.append("Tailgate")
    if e.sunroof and _is_open(e.sunroof.open_status):
        found.append("Sunroof")
    if e.tank_lid and _is_open(e.tank_lid.open_status):
        found.append("Charge port lid")
    if not found and None in (*_side(e.doors).values(), *_side(e.windows).values()):
        return None
    return found


def failed_lights(h: Health) -> list[str]:
    return [
        name.removesuffix(LIGHT_SUFFIX).replace("_", " ").capitalize()
        for name, value in vars(h).items()
        if isinstance(value, ExteriorLightWarning) and value == ExteriorLightWarning.FAILURE
    ]


def warnings(h: Health | None) -> list[str] | None:
    if h is None:
        return None
    found = []
    if h.service_warning in SERVICE_SOON:
        found.append("Service soon")
    elif h.service_warning not in (ServiceWarning.UNSPECIFIED, ServiceWarning.NO_WARNING):
        found.append("Service due")
    for key, label in FLUIDS:
        if getattr(h, key) not in (UNREPORTED, NO_WARNING):
            found.append(f"{label} low")
    for key, label in POSITIONS:
        if getattr(h, f"{key}_tyre_pressure_warning") not in (TyrePressureWarning.UNSPECIFIED, TyrePressureWarning.NO_WARNING):
            found.append(f"{label} tyre pressure")
    lights = failed_lights(h)
    if lights:
        found.append(f"Light failure: {', '.join(lights).lower()}")
    if h.low_voltage_battery_warning == LowVoltageBatteryWarning.TOO_LOW:
        found.append("12V battery low")
    return found


def online(a: Availability | None) -> bool | None:
    if a is None or a.availability_status == AvailabilityStatus.UNSPECIFIED:
        return None
    return a.availability_status == AvailabilityStatus.AVAILABLE


def outside_c(r: Readings) -> float | None:
    return None if r.weather is None else r.weather.temperature_celsius


def status(r: Readings) -> dict:
    return {
        "online": online(r.availability),
        "offline_reason": None if r.availability is None or r.availability.unavailable_reason == UnavailableReason.UNSPECIFIED
        else r.availability.unavailable_reason.name.lower(),
        "battery": battery(r.battery, r.target),
        "climate": climate(r.climate),
        "locked": None if r.exterior is None else r.exterior.is_locked,
        "openings": openings(r.exterior),
        "windows_closed": windows_closed(r.exterior),
        "warnings": warnings(r.health),
        "v12_ok": v12_ok(r.health),
        "outside_c": outside_c(r),
        "usage": usage(r.availability),
    }


def odometer_km(o: OdometerStatus | None) -> float | None:
    # An unanswered read comes back as 0 m.
    if o is None or not o.odometer_meters:
        return None
    return round(o.odometer_meters / 1000, 1)


def location(loc: Location | None) -> dict | None:
    if loc is None or loc.coordinate is None:
        return None
    return {
        "lat": loc.coordinate.latitude,
        "lon": loc.coordinate.longitude,
        "heading": loc.heading,
        "altitude": loc.altitude,
        "speed": loc.speed,
        "updated": None if loc.timestamp is None else loc.timestamp.seconds,
    }


def timer(t: ParkingClimateTimer) -> dict:
    return {
        "id": t.timer_id,
        "index": t.index,
        "hour": t.ready_at_hour,
        "minute": t.ready_at_minute,
        "active": t.activated,
        "weekdays": [int(d) for d in t.weekdays],
    }


def _hhmm(t) -> str | None:
    return None if t is None else f"{t.hour:02d}:{t.minute:02d}"


def _door(d) -> dict | None:
    is_open = _open_state(d)
    if is_open is None:
        return None
    return {"open": is_open, "locked": None if d.lock_status == LockStatus.UNSPECIFIED else d.lock_status == LockStatus.LOCKED}


def body(e: ExteriorStatus | None) -> dict | None:
    if e is None:
        return None
    return {
        "locked": e.is_locked,
        "doors": _side(e.doors),
        "windows": _side(e.windows),
        "hood": _door(e.hood.status if e.hood else None),
        "tailgate": _door(e.tailgate.status if e.tailgate else None),
        "sunroof": _open_state(e.sunroof),
        "charge_lid": _open_state(e.tank_lid),
    }


def health(h: Health | None) -> dict | None:
    if h is None:
        return None
    lights = [v for v in vars(h).values() if isinstance(v, ExteriorLightWarning) and v != ExteriorLightWarning.UNSPECIFIED]

    def fluid(key: str) -> bool | None:
        return None if getattr(h, key) == UNREPORTED else getattr(h, key) == NO_WARNING

    return {
        "service_days": h.days_to_service,
        "service_km": h.distance_to_service_km,
        "brake_fluid_ok": fluid("brake_fluid_level_warning"),
        "coolant_ok": fluid("engine_coolant_level_warning"),
        "washer_fluid_ok": fluid("washer_fluid_level_warning"),
        "lights_checked": len(lights),
        "lights_failed": failed_lights(h),
        "v12_ok": v12_ok(h),
        "tyres_kpa": None if not h.front_left_tyre_pressure_kpa else {k: getattr(h, f"{k}_tyre_pressure_kpa") for k, _ in POSITIONS},
    }


def sensors(r: Readings, odometer: OdometerStatus | None, amp_limit: int | None,
            timer: ChargeTimerResponse | None, car: MyCarEntry | None) -> dict:
    t = None if timer is None else timer.timer
    details = None if car is None else car.details
    km = odometer_km(odometer)
    return {
        "status": status(r),
        "body": body(r.exterior),
        "health": health(r.health),
        "temps": {
            "outside_c": outside_c(r),
            "cabin_c": None if r.climate is None else r.climate.current_temperature_celsius,
            # No Polestar API reports it yet; kept so the app shows it once one does.
            "battery_c": None,
        },
        "distance": None if km is None else {
            "odometer_km": round(km),
            "trip_km": round(odometer.trip_meter_manual_km, 1),
            "last_trip_km": round(odometer.trip_meter_automatic_km, 1),
        },
        "charging": {
            "amp_limit": amp_limit,
            "timer": None if t is None else {"start": _hhmm(t.start), "stop": _hhmm(t.stop), "active": t.activated},
        },
        "car": None if details is None else {
            "model": details.model_name,
            "year": details.model_year,
            "software": details.installed_software_version,
            "usage": usage(r.availability),
        },
    }
