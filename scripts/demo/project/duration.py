"""Durations written like `1h30m`."""


def parse_duration(text: str) -> int:
    """Seconds in `text`: units d, h, m, s, for example `2d4h` or `90s`.

    Raises ValueError for anything else, including an empty string.
    """
    raise NotImplementedError
