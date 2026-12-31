# Recipe sources

Where the [kitchen](kitchen.md) finds recipes outside the house, and how it
reads them. Part of [the modules](README.md).

Status: draft, not built. The parts under "Proposal" wait for the owner.

## Design

- **As many sources as possible,** searched together, since recipes differ
  a lot.
- **Recipe services come first,** also those that need a key. Searching
  websites that an admin adds comes later, if the services give too few
  recipes. It is kept as an idea in issue #1033.
- **An admin sets the sources up on a page in the admin panel.**
- **Websites that block AI are skipped** for now when Heem looks for
  recipes. For a link that a person gives, see the open questions.
- **A recipe is imported from a web page** that a person chose or gave the
  address of. The text of a recipe can be pasted too, for a site that
  refuses.

## What was checked

Checked on 31 December 2026.

### Recipe services

| Service | Cost | Search by equipment | May we keep the recipe? |
|---|---|---|---|
| [Wikibooks Cookbook](https://en.wikibooks.org/wiki/Category:Recipes) | Free, no key. About 3,800 pages | By words | **Yes** (CC BY-SA), with the source named |
| [TheMealDB](https://www.themealdb.com/terms_of_use.php) | A free test key for development. An app in an app store needs a paid key, paid once | No | **Yes.** Its terms allow to copy and change what the service gives. Its own artwork needs its name as the source, and what comes from others may need their permission |
| [Spoonacular](https://spoonacular.com/food-api/terms) | Free for 50 points a day, then from $29 a month | **Yes** | **No.** Only the id, the title and the address of the picture. The rest for 1 hour, with permission. All of it has to go when the household stops using the service |
| [Edamam](https://developer.edamam.com/edamam-recipe-api) | From $9 a month | Not checked | **No,** only a few fields, at every normal price. Below $399 a month there are no steps either: it gives the ingredients and a link |

- **Spoonacular and Edamam forbid what the kitchen needs:** to store a
  recipe and change it. They can still help to find one.
- **The free ones are small.** TheMealDB gave 2 recipes for "wings" and
  none for "nibbles". Wikibooks gave 3 for a chicken in a smoker.

### Recipe websites

Pages were asked for once, with a plain request.

| Website | Complete recipe in the page | Names the equipment | Blocks some AI crawlers |
|---|---|---|---|
| RecipeTin Eats (Australia) | Yes | No | One, for training |
| Women's Weekly Food (Australia) | Yes | **Yes** | No |
| SBS Food (Australia) | Yes | No | Yes |
| Hey Grill Hey (smoker) | Yes | No | No |
| Traeger (smoker) | Yes | No | No |
| Vindulge (smoker) | Yes | No | Not checked |
| Serious Eats, Allrecipes | Yes | No | Yes |
| BBC Good Food | Yes | No | Yes |
| Taste (Australia) | Not tested | Not tested | Yes |
| Delicious, Woolworths, Coles (Australia) | Not tested | Not tested | None seen |

- **Most sites publish the recipe in one standard form,**
  [schema.org Recipe](https://schema.org/Recipe), for search engines. So
  one reader serves nearly all of them.
- **Only 1 of the 9 that were tested named the equipment.** It has to be read from the title and
  the steps, and a person can correct it.
- **"Blocks AI" is read from `robots.txt`,** by the names of eight known
  crawlers. It says what a site wants, not what its terms say.

## Proposal

For the owner to agree to or correct.

### Searching

| When | Source | How |
|---|---|---|
| First | Wikibooks | On from the start, no key |
| First | TheMealDB, Spoonacular | With the household's own key, kept in the [vault](../server/vault.md) |
| Later | A website the admin adds | Through the household's own [web search](live-information.md#the-web-search), limited to that site |

- **The admin page lists the sources,** each with a switch and a test.
- **For a service that forbids storing,** Heem uses it only to find the
  original page, and imports from there. Nothing that the service itself
  gave is stored, also not in the saved conversation or a log: there only
  the link to the original page stays. When that page cannot be read, the
  assistant gives only the link, and asks to paste the text.
- **Edamam is left out:** it gives no steps at a normal price.

### Reading a page

- **The server opens public web addresses only.** It checks the address it
  really connects to, at the moment it connects and again after each
  redirect, and limits size and time. The same holds for a picture.
- It sends no cookies, no key of a service and nothing about the person.
- **Everything from outside marks the turn:** a page, an answer of a recipe
  service, and pasted text. See
  [safety in a home](../harness/tools.md#safety-in-a-home).
- The source is always shown with the recipe.
- An imported recipe stays in the household. It is not published.

## Open questions

- Is the section "Proposal" agreed: how each source is searched, and how a
  page is read?
- "Skip these websites for now": does that hold for a link that a person
  gives too?
  Reading: yes. Heem says that the site blocks AI readers, and asks to
  paste the text of the recipe.
