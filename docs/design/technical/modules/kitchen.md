# Kitchen

The recipes and the pantry of a household, and the tools an assistant gets
for them. Part of [the modules](README.md).

Status: draft, not built. The parts under "Proposal" wait for the owner.

Two parts have a document of their own:

- [Recipe sources](recipe-sources.md): where recipes from outside come from.
- [Equipment](../server/equipment.md): what the household owns, such as a
  smoker.

This is an implementation of our own. No earlier project is a model for it.

## Order of building

1. Recipes and equipment: make, import, search, rate and note.
2. The pantry.

## Recipes

- **A person makes a recipe and changes all of it later.** A recipe can
  also be imported, or found outside and saved.
- **A recipe has tags,** and says which equipment it needs, such as an oven,
  a smoker, a barbecue, a deep fryer or a frying pan.
- **Everyone in the household sees all of it:** the recipes, and each
  rating, review and note with who wrote it.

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
  question, so that it can be rated, noted and changed.
- **Heem asks whether to store the picture too.** When the source names one
  picture, it is that one. When the page has several, the person picks one.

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

- **A recipe gets a warning label** when it has something that somebody in
  the household is known not to eat. Without a known allergy there is no
  label.
- **A person can ask to leave those recipes out.** Then the allergies of
  the people at the table count. When nobody says who joins, that is the
  whole household.
- **A recipe that Heem cannot judge stays in that list, with the label "not
  sure",** such as one with a stock cube.
- **Allergies are shared with the household.** Each person has a field for
  them that everyone can see. The rest of "About you" stays private. See
  [memory](../harness/memory.md#the-first-version-about-you).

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

## Proposal

For the owner to agree to or correct.

### What is kept

```text
equipment --"needs"-- recipe --"uses"-- product --"in stock"-- pantry
(our smoker)            |               (rice)
                        +-- tags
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
| `kitchen.recipe_save` | Make or change a recipe |
| `kitchen.recipe_import` | Read a recipe from an address or from pasted text |
| `kitchen.recipe_review` | Add a rating, a review or a note |
| `kitchen.pantry_read` | What is in the pantry |
| `kitchen.pantry_change` | Add, use up or correct a product |

A small local model chooses badly from a long list, so there are few.

### Later

Cooking step by step with timers, a meal plan, expiry dates, barcodes, low
stock to the shopping list, and importing a supermarket's order email.

## Open questions

- "Leave reviews for myself in the past" (dictated): what is a review?
  Reading: a text with a date that a person writes after cooking, to read
  back the next time.
- A recipe is stored without a question when cooking starts. When does the
  question about the picture come?
  Reading: at that same moment, and cooking does not wait for the answer.
