# Kitchen

The pantry, the recipes and the cooking equipment of a household, and the
tools an assistant gets for them. Part of [the modules](README.md).

Status: investigation. "What it does" is what the owner asked for. The
rest is a proposal and waits for the open questions.

## What it does

### Pantry

- A person lists what is in the pantry, and adds to it.

### Recipes

- **A person makes a recipe and changes all of it later.** A recipe can
  also be imported, or found on the web and saved.
- **A recipe has tags.**
- **A recipe says which equipment it needs,** such as an oven, a smoker, a
  barbecue, a deep fryer or a frying pan.
- **A person rates a recipe and writes reviews** to read back later.
- **A person adds correcting notes to any recipe afterwards,** also to an
  imported one.

### Equipment

- **Heem knows which equipment the household has,** by make and model where
  that matters. "How do I make chicken nibbles on the smoker?" is answered
  for the smoker in this house.

### Finding a recipe

1. The recipes of the household come first: made here and imported.
2. When none fits, the assistant searches the web.
3. It gives what it found, and asks whether to save it.

## What was checked

Checked on 31 December 2026.

### The earlier voice assistant

It had a research document on a kitchen, and a first version that was
built. They are a reference only: no code is taken over.

| Subject | Researched | Built | Use here |
|---|---|---|---|
| Pantry as a list of bookings, with undo | Yes | Yes | Keep the idea |
| "About 250 grams" | Yes | Yes. The amount then counts as unknown | Open, see the questions |
| Products made by voice, without a form first | Yes | Yes | Keep |
| Low stock goes on the shopping list | Yes | Yes | Keep, later part |
| Recipes by voice | Yes | Yes | Keep |
| Import from a web address | Yes | No | Needed now |
| What can I make with what is here | Yes | Yes | Keep |
| Allergies | Yes | Yes, with a fixed list of 14 allergens | Open, see the questions |
| Cooking step by step, a meal plan, barcodes, expiry dates | Yes | No | Later |
| Equipment | Only named as Mealie's "missing tools" | No | **New** |
| Ratings and reviews | A rating and a note for each time cooked | No | **New** |
| Correcting notes, changing a recipe | One notes field | No, only save and forget | **New** |
| Searching the web for a recipe | No, the model made one up | No | **New** |

What no longer holds from that research:

- It was written for TypeScript and for modules that keep their own
  storage. Here the feature is part of the system, and the module is only
  its tools.
- It proposed 21 tools. A small local model chooses badly from a long
  list, and a module is given whole, so the list has to be short.
- Its supermarket part assumes the Netherlands, which it says is not
  confirmed.
- A cup and a tablespoon differ by country, so both have to be a setting
  of the household. It had this for the cup only.

### Recipes on the web

Ten recipe pages were asked for once, with a plain request.

| Result | Pages |
|---|---|
| A complete recipe in the page, as [schema.org Recipe](https://schema.org/Recipe) | 8: RecipeTin Eats, Serious Eats, Allrecipes, BBC Good Food, Leuke Recepten, Hey Grill Hey, Vindulge, Traeger |
| The page has no such recipe | 1: an old page of Smoking-Meat |
| Refused (403) | 1: Albert Heijn's Allerhande, its overview page |

- **None of the 8 names the equipment.** The standard has fields for it
  (`tool`, `cookingMethod`), but all left them empty, and
  [Google's guide](https://developers.google.com/search/docs/appearance/structured-data/recipe)
  for these pages does not ask for them. So the equipment has to be read
  from the title and the steps, and the person has to be able to correct
  it.
- **Some sites refuse a server.** Users of
  [Mealie](https://github.com/mealie-recipes/mealie/discussions/4828)
  report the same. Heem needs a second way in: pasting the text.
- **Import can be small.** The recipe is JSON inside the page. The Rust
  crates made for it are small and look little maintained, so reading it
  ourselves is likely the better way. To settle when building.

### What Heem has and lacks

| Part | State |
|---|---|
| Lists, timers, cards, the tool gateway | Built. The shopping list and the step timers are these |
| `web_search` | Built. It gives titles and short texts, not whole pages |
| Reading a web page | **Missing.** [Live information](live-information.md#the-tools) leaves it out of its first part |
| The pantry as a household thing | Decided in [identity and sharing](../server/identity-and-sharing.md) |
| What a person does not eat | One line of free text on "About you", see [memory](../harness/memory.md#the-first-version-about-you). It is told only when it is certain who speaks |
| "Remember this recipe" | Goes to a private note now (decision 2538). It would go to the recipes |

## Proposal

For the owner to agree to or correct.

### What is kept

```text
equipment --"needs"-- recipe --"uses"-- product --"in stock"-- pantry
(our smoker)            |               (rice)
                        +-- tags
                        +-- correcting notes
                        +-- times cooked: date, rating, review
```

- **Equipment is a list of its own, not a tag.** Each piece has a kind
  (smoker, oven, deep fryer), a name, and what it can do, such as its
  lowest and highest temperature. A recipe asks for a kind, so it fits any
  smoker. Tags stay free words, such as "quick" or "birthday".
- **A review belongs to one time of cooking.** So "it was too salty last
  time" has a date, and the rating of a recipe is made from them.
- **Where a recipe came from is kept:** made here, imported with its
  address, or an idea of the assistant.

### The tools

Eight, in one module.

| Tool | What it does |
|---|---|
| `kitchen.pantry_read` | What is in the pantry, or how much of one product |
| `kitchen.pantry_change` | Add, use up or correct a product |
| `kitchen.recipe_find` | Search the recipes, by words, equipment, tags, time and what is in the pantry |
| `kitchen.recipe_read` | One recipe, with its notes and last reviews |
| `kitchen.recipe_save` | Make or change a recipe |
| `kitchen.recipe_import` | Read a recipe from a web address or from pasted text |
| `kitchen.recipe_review` | Add a rating, a review or a correcting note |
| `kitchen.equipment` | Read or change the equipment |

### Reading a recipe page

- The address may be any public site, so the server refuses addresses
  inside the home network, also after a redirect, and limits size and time.
- The text comes from outside, so it marks the turn, as a search does. See
  [safety in a home](../harness/tools.md#safety-in-a-home).
- The source is always shown with the recipe.

### Later

Cooking step by step with timers, a meal plan, expiry dates, barcodes, low
stock to the shopping list, and importing a supermarket's order email.

## Open questions

- Which part is built first: the recipes with equipment, the pantry, or
  both in a thin version?
- How exact is the pantry: amounts, or only "have, low, out"?
- Who sees a person's ratings, reviews and correcting notes?
- What does Heem do with allergies and with what a person does not eat,
  when it gives a recipe?
- May the kitchen read a whole web page to import a recipe?
  Suggested answer: yes, only the page the person chose or pasted. Pasting
  the text of a recipe works too, for sites that refuse.
- What does a correcting note do to the recipe?
  Suggested answer: it stays beside the recipe and the assistant says it
  when the recipe is used. On request it is worked into the recipe, and the
  earlier version is kept.
- What happens when the only good recipe is for equipment the household
  does not have?
  Suggested answer: recipes for the household's own equipment come first.
  Otherwise the assistant offers to adapt one, and says that it is adapted.
- Is what was used taken off the pantry after cooking?
  Suggested answer: the assistant asks once, at the end, and "undo" puts it
  back.
