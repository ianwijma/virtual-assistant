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

- **A picture file may be up to 20 MB** to start with, tuned while
  building. A gallery has no limit on how many pictures it holds, and
  there is none on total storage, unless that turns out to be a
  problem.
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

1. How do wallpaper pictures reach the server and the devices? Built
   for now: over HTTP, like person photos. An admin, or a member where
   the gallery allows it, uploads a picture with a POST to
   `/wallpapers/galleries/{gallery_id}/pictures`, and a signed-in device
   fetches the scaled copy with a GET from
   `/wallpapers/pictures/{picture_id}`.
   Suggested answer: over HTTP, like person photos, as built.

2. How large is the scaled copy of a wallpaper picture that the server
   keeps? Built for now: it fits inside 2560 by 2560 pixels, a smaller
   picture is not enlarged, and it is saved as JPEG at quality 85.
   Suggested answer: inside 2560 pixels, as JPEG at quality 85, tuned
   while building.

3. The Wallpapers work package says a wallpaper is assigned "to a device
   or person", while this design says a gallery is assigned to one
   household device or to all of them. The package also cites decision
   1524 for who may add and remove pictures, where that decision is
   1537. Built for now: a device or all household devices, as this
   design says.
   Suggested answer: the design holds, and the package text is corrected
   to "a device or all household devices" and to decision 1537.
