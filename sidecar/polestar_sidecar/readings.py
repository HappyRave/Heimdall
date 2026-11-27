from __future__ import annotations

from dataclasses import dataclass

from polestar_api.models.availability import Availability
from polestar_api.models.battery import Battery
from polestar_api.models.charging import TargetSocResponse
from polestar_api.models.climate import ClimatizationInfo
from polestar_api.models.exterior import ExteriorStatus
from polestar_api.models.health import Health
from polestar_api.models.weather import WeatherReport


@dataclass(frozen=True)
class Readings:
    battery: Battery | None
    exterior: ExteriorStatus | None
    climate: ClimatizationInfo | None
    health: Health | None
    weather: WeatherReport | None
    availability: Availability | None
    target: TargetSocResponse | None
