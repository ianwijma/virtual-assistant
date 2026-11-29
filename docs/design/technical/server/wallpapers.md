# Wallpapers

The galleries of pictures that household tablets show behind their idle
screen. Part of [the server design](README.md).

Status: draft. How a wallpaper looks is in
[glass](../../visual/glass.md) and
[household tablet](../../visual/tablet.md).

## Galleries

- **A gallery is a named set of pictures.** An admin makes it in the
  [admin panel](../clients/web-admin.md).
- **An admin assigns a gallery** to one household device or to all of
  them. A device shows one gallery. A gallery assigned to that device
  wins over one assigned to all household devices.
- **Only household devices show a wallpaper.** Every other screen shows
  the system's own backdrop, and so does a household device that has no
  gallery.
- **A household tablet shows the wallpaper in full** while no assistant
  is active. In low-power mode the screen is black and shows none.
- **A gallery belongs to the household.** Its records are in the
  household log, so every household device can follow them. See
  [data and sync](data-and-sync.md).

## Pictures

- **Photos in the common formats can be added.** The server keeps one
  scaled-down copy, and each device crops it to its own screen, with the
  centre kept, since tablets differ in shape.
- **A device keeps the pictures of its gallery on the device,** so the
  idle screen shows them while home cannot be reached. Removing a picture
  or a gallery tells the devices to drop it.
- **The pictures change by themselves, in order, with a slow fade.**
  None is skipped. The time
  between them is a setting of each gallery, from one minute to a day,
  and starts at 5 minutes. With reduced motion the fade is at most a
  short one.
- **Members will be able to add pictures** to a gallery when an admin
  allows it, for each gallery, so that a household can keep one gallery
  closed. The member who added a picture, and any admin, may remove it.
  Guests cannot add pictures. This comes close to the first release; the
  first release has galleries made by an admin.

## Open questions

- The limits on pictures: their size, how many a gallery holds, and the
  storage they may take. This can be settled while building.
