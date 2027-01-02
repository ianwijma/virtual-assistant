# Kitchen

The recipes and the pantry of a household, and the tools an assistant gets
for them. Part of [the modules](README.md).

Status: draft, not built.

Two parts have a document of their own:

- [Recipe sources](recipe-sources.md): where recipes from outside come from.
- [Equipment](../server/equipment.md): what the household owns, such as a
  smoker.

This is an implementation of our own. No earlier project is a model for it.

## Order of building

1. Recipes and equipment: make, import, search, rate and note.
2. The pantry.

## Recipes

- **A person makes a recipe and changes all of it later,** by hand or by
  telling an assistant. A recipe can also be imported, or found outside and
  saved.
- **A recipe has a photo of its own,** next to the photos of its reviews.
- **A recipe has tags,** and says which equipment it needs, such as an oven,
  a smoker, a barbecue, a deep fryer or a frying pan.
- **Everyone in the household sees all of it:** the recipes, and each
  rating, review and note with who wrote it.
- **A recipe is for the household by default. A person can make their own
  recipe private.** Then only they see it, with everything that belongs to
  it. A rating, review or note cannot be private by itself.
- **Two people may each have a recipe for the same dish.** Who asks for it
  gets both: the one of the household and their own private one. Never the
  private one of somebody else, and nothing says that it exists.
- **A recipe shows who made it, and whether it is private.**
- **"Remember this recipe" stores it here,** for the household. "Just for
  me" makes it private. It is no longer kept as a note.

### Finding a recipe

"How do I make chicken nibbles on the smoker?"

1. Heem knows which smoker the household has.
2. The household's own recipes come first: made here and imported.
3. When none fits, the assistant searches the
   [sources outside](recipe-sources.md).
4. It gives what it found, and asks whether to save it.

**A recipe for equipment that the household does not have is still shown.**
The assistant offers to adapt it to what is there. The person can also
follow it as it is, since they may own something that Heem does not know
yet.

### A recipe from outside

- **It is stored as soon as somebody starts to cook it,** without a
  question, so that it can be rated, noted and changed. This holds for
  every source, see [saving](recipe-sources.md#saving).
- **Heem asks whether to store the picture too.** When the source names one
  picture, it is that one. When the page has several, the person picks one.

### Photos with the steps

- **A step can have photos,** so that a recipe becomes a visual guide: this
  is how the meat looks when it is time to wrap it.
- **A person adds one while cooking or later,** to a step that is there
  already, by hand or by telling the assistant which step it belongs to.
- **The photos show with their step** the next time somebody cooks it.
- **A photo belongs to its step.** It stays with it when the steps get
  another order or the text changes.
- **Everyone who sees the recipe sees them,** with who took each one.

### Sending a recipe to somebody

- **A recipe can be sent to somebody outside the household as a file,** a
  PDF with its steps and photos. The person sends it with any app they
  like. Nothing at home is opened to the internet for it.
- **The server makes the file, and the person sends it.** An assistant can
  make it when asked, and does not send it to anybody by itself.
- **Who may make one,** and what is in it, is under the open questions. The
  server checks it when the file is made and again when it is fetched.
- A web link comes later, as an idea in issue #1035.

### Ratings, reviews and notes

- **A person rates a recipe and writes a review,** with its date, to read
  back the next time.
- **At a review Heem asks for a photo of the dish.** So the household gets
  a recipe book with pictures of its own.
- **A correcting note stays beside the recipe** at first. The assistant
  says it when the recipe is used.
- **The assistant offers to work a note into the recipe,** with a concrete
  change. For "a little less salt" in a recipe with 25 g of salt: "I can
  keep this as a note, or change the recipe to 20 g." The recipe changes
  only after a yes.
- **A recipe keeps its history of changes:** who changed what, when, from
  what to what. The history is part of the recipe, and each change is in
  the audit log too.

### Allergies and what people do not eat

- **Allergies are shared with the household.** Each person has a field for
  them that every member can see. The rest of "About you" stays private,
  also what a person does not eat for another reason. See
  [memory](../harness/memory.md#the-first-version-about-you).
- **Only that field is used** for the label and the filter.
- **A recipe has a list of the allergens in it,** which a person can fill
  in and change. Heem reads the ingredients as well. An allergen counts when
  either of the two has it.
- **A recipe gets a warning label** when it has something that somebody in
  the household is allergic to. Without a known allergy there is no label.
- **A person can ask to leave those recipes out.** Then the allergies of
  the people at the table count. When nobody says who joins, that is the
  whole household.
- **A recipe with a known match is always left out of that list,** also when
  something else in it is unclear. Only one without a known match that Heem
  cannot judge stays, with the label "not sure", such as one with a stock
  cube.
- **The filter runs on the server at home.** No allergy and no name goes to
  a source outside.

## Pantry

- A person lists what is in the pantry, and adds to it.
- **An amount is kept as an exact number.** A person may say it roughly:
  "about 2 kilos" is written down as 2 kg, and nothing marks it as rough.
- **After cooking the assistant asks once** whether to take what was used
  off the pantry. "Undo" puts it back.

## Units

Metric, with the measures of Australia first: a cup is 250 ml and a
tablespoon is **20 ml**. A recipe from abroad often means 15 ml, so the
amount is kept with the measure of its source.

## How it works

### What is kept

```text
equipment --"needs"-- recipe --"uses"-- product --"in stock"-- pantry
(our smoker)            |               (rice)
                        +-- its own photo, tags, allergens
                        +-- steps: order, text, photos
                        +-- correcting notes
                        +-- reviews: date, person, rating, text, photo
                        +-- history of changes
```

- **A recipe asks for a kind of equipment,** such as "smoker", so it fits
  any smoker. Tags stay free words, such as "quick" or "birthday".
- **Where a recipe came from is kept,** with its address.

### The tools

| Tool | What it does |
|---|---|
| `kitchen.recipe_find` | Search our own recipes: words, equipment, tags, time, allergies, and later the pantry |
| `kitchen.recipe_search_outside` | Search the sources outside |
| `kitchen.recipe_read` | One recipe, with its notes and last reviews |
| `kitchen.recipe_save` | Make or change a recipe, also add a photo to a step |
| `kitchen.recipe_import` | Read a recipe from an address or from pasted text |
| `kitchen.recipe_review` | Add a rating, a review or a note |
| `kitchen.pantry_read` | What is in the pantry |
| `kitchen.pantry_change` | Add, use up or correct a product |

A small local model chooses badly from a long list, so there are few.

### A private recipe

It works as a private list does, see [lists](../server/lists.md).

- **Making a recipe private moves it** from the household to its maker,
  with its reviews, notes, history and pictures. It goes from everyone
  else's devices, and from a device that was away as soon as it is back. A
  change that somebody else still had waiting is refused. Sharing it with
  the household does the reverse.
- **Only the person who made it can make it private.**
- **A household device keeps no private recipe.** It shows one only while
  its maker asks for it there, by the rules of
  [reply tags](../voice/reply-tags.md) for who may go on.
- **The audit log says that a recipe was changed, by whom and when,** never
  its name or what changed. This holds for every recipe from the start, so
  that one made private later is not named in older entries. The recipe's
  own history has the rest.
- **What was said about it is a conversation,** so an admin can read it in
  the [request timeline](../clients/web-admin.md#the-request-timeline), as
  everything else that was said, and that is logged.

### Pictures

- A device never loads a picture from the website itself, since that shows
  the address of the house to it. The server fetches it.
- Who may see a recipe may see its pictures, and nobody else. This holds
  for the pictures in its history too.
- Each step has an id of its own that never changes. A photo refers to that
  id, not to the number of the step.
- The server checks the kind and the size of a picture, and takes the place
  and other hidden details out of a photo before it stores it.

### Text from outside

- A recipe that came from outside stays marked as such after it is stored.
  Reading it marks the turn again. See
  [safety in a home](../harness/tools.md#safety-in-a-home).
- The kitchen changes something only on what the person asked or agreed to,
  never on what a text says. The model has to keep to this: the server
  cannot see whether the person said yes, as with "About you".
- So the server limits the harm. A turn that read text from outside cannot
  delete a recipe, a product or a piece of equipment. It can still change
  one, such as taking what was cooked off the pantry: a recipe can be put
  back from its history, and the pantry with "undo".

### Later

Cooking step by step with timers, a meal plan, expiry dates, barcodes, low
stock to the shopping list, and importing a supermarket's order email.

## Open questions

- What goes into the file of a recipe that is sent to somebody?
  Reading: only what is needed to cook it: the title and the recipe's own
  photo, servings and time, the ingredients with their amounts, the steps
  with their photos, the kinds of equipment ("smoker", never our own
  piece), the allergens in the recipe (never who is allergic), and the
  source with its link and licence. The person's own reviews, with their
  photos, and the notes go along only when they choose that. Heem adds no
  names, and shows the file before it is sent, since a text or a photo may
  show something private.
- Who may make that file?
  Reading: every member, for a recipe of the household. The file of a
  private recipe is made only for its maker, on a device of their own. A
  guest, or a voice that is not recognised, makes none.
- Who may take a photo off a step, and what happens when a step is removed?
  Reading: every member may, as with any change to the recipe. A removed
  step takes its photos along. Both stay in the history, and come back when
  the older version is put back.
- "Just the recipes, nothing below it", about what can be private: what does
  that mean for the ratings, reviews and notes?
  Reading: they follow their recipe, and have no switch of their own.
- What does a guest, or a voice that is not recognised, get to do in the
  kitchen?
  Reading: the rule for all household things holds: they may read and
  change the recipes and the pantry, see
  [identity and sharing](../server/identity-and-sharing.md). They see no
  private recipe, and add no rating, review, note or photo, since those
  carry a person's name. What they change shows "a guest" in the history.
  The warning label and the filter work for them too, without saying who
  has which allergy. For them the filter always takes the whole household:
  choosing who is at the table would show who has it.
- "Leave reviews for myself in the past" (dictated): what is a review?
  Reading: a text with a date that a person writes after cooking, to read
  back the next time.
- A recipe is stored without a question when cooking starts. When does the
  question about the picture come?
  Reading: at that same moment, and cooking does not wait for the answer.
