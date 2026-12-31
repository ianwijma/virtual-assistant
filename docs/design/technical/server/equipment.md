# Equipment

What the household owns, with its specifications. The
[kitchen](../modules/kitchen.md) is the first to use it. Part of
[the server design](README.md).

Status: draft, not built.

## Design

- **Equipment is a part of the system of its own,** not of the kitchen. It
  can later hold anything in the house: a drill, a server, a tablet.
- **The first version is for the kitchen only.** Nothing is built for other
  equipment yet, but the tables and the code are made so that it can be
  added.
- **Each piece says where it belongs,** such as "kitchen". The kitchen
  shows and searches only its own equipment.
- **A piece has specifications,** each with a name and a value that a person
  can choose freely, since a smoker and a tablet have nothing in common.
- **Most fields may stay empty,** so that a piece is entered with as little
  as "a deep fryer".

### Entering it

| Way | How |
|---|---|
| By telling an assistant | "I have a pellet smoker of this make." The assistant looks up the model on the web, and fills in the specifications |
| By hand | On a page in the admin panel |
| Both | Entered by the assistant, and corrected on the page |

- **The assistant shows what it found before it saves it,** as text from the
  web can be wrong or about another model. It marks the turn, as every text
  from outside. See [safety in a home](../harness/tools.md#safety-in-a-home).
- **A serial number never goes into a web search.** The make and the model
  are enough to look a piece up.

### What is kept

| Table | One row is | Columns |
|---|---|---|
| `equipment` | One piece | Name; and optional: kind (smoker, oven), make, model, year, serial number, note |
| `equipment_areas` | One place where a piece belongs | The piece, the area (kitchen) |
| `equipment_specifications` | One specification of a piece | The piece, name, value; and optional: unit, where it came from (a person, or a web address) |

- What every piece can have is a column. Only what differs is a
  specification.
- The kind comes from a list, since recipes are matched on it. The assistant
  fills it in from the name when it can.

### The tools

`equipment.find` and `equipment.save`, in a module of their own, so that
they serve more than the kitchen later.

## Open questions

- "Most fields to be optional": which one has to be filled in?
  Reading: only the name. Without a kind, a piece is not matched to recipes,
  and the assistant asks for it once.
- Who may change the equipment?
  Reading: it is a household thing, so the rule for all of those holds, see
  [identity and sharing](identity-and-sharing.md): members and guests may.
  Its page in the admin panel is open to every member, as an exception to
  the rule in [the admin panel](../clients/web-admin.md) that a member sees
  no feature pages there.
