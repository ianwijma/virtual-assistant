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
  them.
- **Only household devices show a wallpaper.** Every other screen shows
  the system's own backdrop, and so does a household device that has no
  gallery.
- **A household tablet shows the wallpaper in full** while no assistant
  is active. In low-power mode the screen is black and shows none.
- **A gallery belongs to the household.** Its records are in the
  household log, so every household device can follow them. See
  [data and sync](data-and-sync.md).

## Pictures

- **Photos in the common formats can be added.** They are scaled down,
  and shown cropped to fill the screen with the centre kept.
- **A device keeps the pictures of its gallery on the device,** so the
  idle screen shows them while home cannot be reached. Removing a picture
  or a gallery tells the devices to drop it.
- **The pictures change by themselves, with a slow fade.** The time
  between them is a setting of each gallery, from one minute to a day,
  and starts at 5 minutes. With reduced motion the fade is at most a
  short one.
- **Members will be able to add pictures** to a gallery when an admin
  allows it. Guests cannot. This comes close to the first release; the
  first release has galleries made by an admin.

## Open questions

- How an admin allows members to add pictures: for the whole household,
  or for each gallery. Recommendation: for each gallery.
- Whether a device can have more than one gallery, and which one wins
  when a device is assigned a gallery and all household devices are
  assigned another. Recommendation: one gallery per device, and the one
  assigned to the device wins, as with other settings.
- Whether pictures change in order or at random. Recommendation: in
  order, so that none is skipped.
- Who may remove a picture a member added. Recommendation: the member
  and any admin.
- The limits on pictures: their size, how many a gallery holds, and the
  storage they may take. This can be settled while building.
- Whether the server cuts a picture to a fixed shape or each device
  crops it to its own screen. Recommendation: the server keeps one
  scaled-down copy and each device crops it, since tablets differ.
