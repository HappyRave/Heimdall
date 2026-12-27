from polestar_api.models.availability import Availability, AvailabilityStatus, UnavailableReason, UsageMode
from polestar_api.models.battery import ChargingStatus, ChargingType
from polestar_api.models.charging import TargetSocResponse
from polestar_api.models.climate import ClimatizationInfo, ClimatizationRunningStatus
from polestar_api.models.climatization import HeatingIntensity
from polestar_api.models.exterior import (
    DoorStatus,
    DoorsStatus,
    HoodStatus,
    LockStatus,
    OpenStatus,
    SunroofStatus,
    TailgateStatus,
    TankLidStatus,
    WindowStatus,
    WindowsStatus,
)
from polestar_api.models.health import ExteriorLightWarning, LowVoltageBatteryWarning, ServiceWarning, TyrePressureWarning, WasherFluidLevelWarning
from polestar_api.models.odometer import OdometerStatus
from polestar_api.models.weather import WeatherReport

from polestar_sidecar import snapshot
from polestar_sidecar.readings import Readings

from . import fakes


def readings(**kw) -> Readings:
    base = dict(
        battery=fakes.battery(), exterior=fakes.exterior(), climate=ClimatizationInfo(), health=fakes.health(),
        weather=WeatherReport(temperature_celsius=1.8), availability=Availability(availability_status=AvailabilityStatus.AVAILABLE),
        target=TargetSocResponse(target_level=90),
    )
    return Readings(**(base | kw))


def test_battery_maps_the_values_the_popup_shows():
    b = snapshot.battery(fakes.battery(charging_status=ChargingStatus.CHARGING, power_watts=11040, current_amps=16,
                                       time_to_full=230, charging_type=ChargingType.AC), TargetSocResponse(target_level=90))
    assert b["soc"] == 90 and b["range_km"] == 320
    assert b["charging"] == "charging" and b["plugged"] is True and b["type"] == "AC"
    assert b["power_kw"] == 11.0 and b["amps"] == 16
    assert b["minutes_to_target"] == 230 and b["target"] == 90
    assert b["updated"] == 1795787736


def test_battery_without_charge_type_or_data():
    assert snapshot.battery(fakes.battery(charging_type=ChargingType.NONE), None)["type"] is None
    assert snapshot.battery(None, None) is None


def test_climate_running_with_seat_levels():
    c = snapshot.climate(ClimatizationInfo(
        running_status=ClimatizationRunningStatus.ACTIVE, time_remaining=18, target_temperature_celsius=22.0,
        front_left_seat=HeatingIntensity.LEVEL3, rear_left_seat=HeatingIntensity.LEVEL2,
        front_right_seat=HeatingIntensity.OFF, steering_wheel=HeatingIntensity.LEVEL2,
    ))
    assert c["running"] is True and c["starting"] is False
    assert c["minutes_left"] == 18 and c["target_c"] == 22.0 and c["cabin_c"] is None
    assert c["seats"] == {"fl": 3, "fr": 0, "rl": 2, "rr": None}, "off is 0, not reported is None"
    assert c["wheel"] == 2


def test_heat_the_car_does_not_report_is_unknown_not_off():
    # A Polestar 2 heats the wheel but reports UNSPECIFIED for it while climate runs.
    c = snapshot.climate(ClimatizationInfo(
        running_status=ClimatizationRunningStatus.ACTIVE, steering_wheel=HeatingIntensity.UNSPECIFIED,
        front_left_seat=HeatingIntensity.UNSPECIFIED,
    ))
    assert c["wheel"] is None
    assert c["seats"]["fl"] is None


def test_climate_starting_is_not_running():
    c = snapshot.climate(ClimatizationInfo(running_status=ClimatizationRunningStatus.START_ATTEMPT))
    assert c["running"] is False and c["starting"] is True


def test_openings_lists_open_and_ajar_parts():
    e = fakes.exterior(
        doors=DoorsStatus(front_left=DoorStatus(open_status=OpenStatus.AJAR)),
        windows=WindowsStatus(rear_left=WindowStatus(open_status=OpenStatus.OPEN)),
        hood=HoodStatus(status=DoorStatus(open_status=OpenStatus.OPEN)),
    )
    assert snapshot.openings(e) == ["Front left door", "Rear left window", "Hood"]
    e = fakes.exterior(
        tailgate=TailgateStatus(status=DoorStatus(open_status=OpenStatus.AJAR)),
        sunroof=SunroofStatus(open_status=OpenStatus.OPEN),
        tank_lid=TankLidStatus(open_status=OpenStatus.OPEN),
    )
    assert snapshot.openings(e) == ["Tailgate", "Sunroof", "Charge port lid"]


def test_body_tells_unreported_parts_from_closed_ones():
    e = fakes.exterior(
        doors=DoorsStatus(front_left=DoorStatus(open_status=OpenStatus.CLOSED)),
        hood=HoodStatus(status=DoorStatus(lock_status=LockStatus.LOCKED)),
        tailgate=TailgateStatus(status=DoorStatus(open_status=OpenStatus.CLOSED, lock_status=LockStatus.LOCKED)),
        tank_lid=TankLidStatus(open_status=OpenStatus.OPEN),
    )
    b = snapshot.body(e)
    assert b["doors"] == {"front_left": False, "front_right": None, "rear_left": None, "rear_right": None}
    assert b["hood"] is None
    assert b["tailgate"] == {"open": False, "locked": True}
    assert (b["sunroof"], b["charge_lid"]) == (None, True)


def test_parts_the_car_did_not_answer_are_missing():
    assert snapshot.body(None) is None
    assert snapshot.health(None) is None
    assert snapshot.climate(None) is None
    assert snapshot.location(None) is None
    assert snapshot.v12_ok(None) is None
    assert snapshot.warnings(None) is None
    assert snapshot.openings(None) is None
    assert snapshot.windows_closed(None) is None
    assert snapshot.online(Availability()) is None


def test_nothing_open_needs_every_door_and_window_reported():
    assert snapshot.openings(fakes.exterior()) == []
    three = {k: DoorStatus(open_status=OpenStatus.CLOSED) for k in ("front_left", "front_right", "rear_left")}
    assert snapshot.openings(fakes.exterior(doors=DoorsStatus(**three))) is None
    assert snapshot.openings(fakes.exterior(windows=None)) is None
    open_door = DoorsStatus(front_left=DoorStatus(open_status=OpenStatus.OPEN))
    assert snapshot.openings(fakes.exterior(doors=open_door)) == ["Front left door"], "what is open still counts"


def test_windows_closed_only_when_all_four_say_so():
    closed, opened = WindowStatus(open_status=OpenStatus.CLOSED), WindowStatus(open_status=OpenStatus.AJAR)
    assert snapshot.windows_closed(fakes.exterior()) is True
    assert snapshot.windows_closed(fakes.exterior(windows=WindowsStatus(front_left=closed, front_right=closed, rear_left=closed))) is None
    assert snapshot.windows_closed(fakes.exterior(windows=WindowsStatus(rear_left=opened))) is False
    assert snapshot.windows_closed(fakes.exterior(windows=None)) is None


def test_no_warnings_on_a_healthy_car():
    assert snapshot.warnings(fakes.health()) == []


def test_warnings_from_health():
    h = fakes.health(
        service_warning=ServiceWarning.DISTANCE_DRIVEN_ALMOST_TIME,
        washer_fluid_level_warning=WasherFluidLevelWarning.TOO_LOW,
        rear_left_tyre_pressure_warning=TyrePressureWarning.LOW_PRESSURE,
        brake_light_left_warning=ExteriorLightWarning.FAILURE,
        low_voltage_battery_warning=LowVoltageBatteryWarning.TOO_LOW,
    )
    assert snapshot.warnings(h) == [
        "Service soon", "Washer fluid low", "Rear left tyre pressure", "Light failure: brake light left", "12V battery low",
    ]


def test_service_due_when_overdue():
    assert snapshot.warnings(fakes.health(service_warning=ServiceWarning.REGULAR_MAINTENANCE_TIME)) == ["Service due"]


def test_status_reports_offline_reason():
    s = snapshot.status(readings(availability=Availability(
        availability_status=AvailabilityStatus.UNAVAILABLE, unavailable_reason=UnavailableReason.POWER_SAVING_MODE)))
    assert s["online"] is False and s["offline_reason"] == "power_saving_mode"


def test_status_of_the_real_dump():
    s = snapshot.status(readings())
    assert s["online"] is True and s["offline_reason"] is None
    assert s["locked"] is True and s["openings"] == [] and s["warnings"] == []
    assert s["v12_ok"] is True and s["outside_c"] == 1.8


def test_odometer_km_treats_zero_as_unanswered():
    assert snapshot.odometer_km(OdometerStatus(odometer_meters=48213460)) == 48213.5
    assert snapshot.odometer_km(OdometerStatus()) is None
    assert snapshot.odometer_km(None) is None


def test_health_counts_only_reported_lights():
    h = snapshot.health(fakes.health(brake_light_left_warning=ExteriorLightWarning.NO_WARNING, fog_light_rear_warning=ExteriorLightWarning.FAILURE))
    assert h["lights_checked"] == 2 and h["lights_failed"] == ["Fog light rear"]
    assert h["washer_fluid_ok"] is True and h["brake_fluid_ok"] is None
    assert h["tyres_kpa"] is None


async def test_sensors_marks_unreported_temperatures():
    car = fakes.FakeCar()
    s = snapshot.sensors(readings(), await car.get_odometer(), 16, await car.get_charge_timer(), await car.get_mycars())
    assert s["temps"] == {"outside_c": 1.8, "cabin_c": None, "battery_c": None}
    assert s["distance"] == {"odometer_km": 48213, "trip_km": 1204.6, "last_trip_km": 12.4}
    assert s["charging"] == {"amp_limit": 16, "timer": {"start": "01:00", "stop": "06:00", "active": False}}
    assert s["car"]["software"] == "5.4.2"
    assert s["body"]["doors"]["rear_left"] is False and s["body"]["sunroof"] is None


def test_usage_mode_in_car_section():
    s = snapshot.sensors(readings(availability=Availability(usage_mode=UsageMode.DRIVING)), None, None, None,
                         fakes.MyCarEntry(details=fakes.CarDetails(model_name="Polestar 2")))
    assert s["car"]["usage"] == "driving"
    assert s["distance"] is None and s["charging"]["timer"] is None
