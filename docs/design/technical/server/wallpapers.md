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
- **Photos in the common formats can be added.** For now the server
  keeps the picture as it was uploaded, not scaled and not converted;
  scaling may come later. Wherever a wallpaper is shown, it covers the
  whole background and keeps its proportions: a tall picture fills the
  width, a wide picture fills the height, and what sticks out is cut
  off, since tablets differ in shape.
- **Pictures go up and down over HTTP,** like person photos. An admin,
  or a member where the gallery allows it, uploads a picture with a POST
  to `/wallpapers/galleries/{gallery_id}/pictures`, and a signed-in
  device fetches it with a GET from `/wallpapers/pictures/{picture_id}`.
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
- **An admin can put the pictures of a gallery in any order,** by
  dragging them on the gallery's page, and the devices show them in that
  order. The server keeps the place of each picture with the picture. A
  new picture goes at the end. When somebody else added or removed a
  picture meanwhile, a new order is not saved, and the page shows the
  gallery as it is now. When two admins order the same pictures, the last
  one to save wins. "Admin pages: features of milestone 3" builds it,
  with the server and device part it needs.
- **The place is stored in one new column,** `picture_position` (INTEGER,
  NOT NULL, default 0), of the table `wallpaper_pictures`. The unique
  index `wallpaper_pictures_in_order` on the gallery and the position
  takes the place of `wallpaper_pictures_by_gallery`. Pictures that are
  there already keep the order they are shown in. The tablets' own
  database does not change.

## Open questions

- Two admins put the same pictures of a gallery in another order. Which
  order holds (decision 2091 covers added and removed pictures only)?
  Reading: the one of the last admin to save.
- When Save stops because somebody else changed the gallery (decision
  2091), what happens to the page's other unsaved changes?
  Reading: only the new order is dropped. Other changes stay on the page,
  unsaved, also a picture added or removed in that gallery.
