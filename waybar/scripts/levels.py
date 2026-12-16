"""Pick a cell's icon for a level the way waybar does, so a menu shows the
same icon as the bar (the brightness menu's sun: the backlight cell's
format-icons in the bar config)."""


def level_icon(icons, percent):
    """waybar's pick: percent / (100 / number of icons), integer, capped at
    the last icon. A single icon (or a plain string) is always that icon."""
    if isinstance(icons, str):
        return icons
    if not icons:
        return ""
    return icons[min(int(percent) // (100 // len(icons)), len(icons) - 1)]
