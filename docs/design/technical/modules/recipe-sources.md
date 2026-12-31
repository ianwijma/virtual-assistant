# Recipe sources

Where the [kitchen](kitchen.md) finds recipes outside the house, and how it
reads them. Part of [the modules](README.md).

Status: draft, not built.

## Design

- **As many sources as possible,** searched together, since recipes differ
  a lot.
- **Recipe services come first,** also those that need a key. Searching
  websites that an admin adds comes later, if the services give too few
  recipes. It is kept as an idea in issue #1033.
- **An admin sets the sources up on a page in the admin panel.** Each has a
  switch and a test.
- **Websites that block AI are skipped** for now when Heem looks for
  recipes. For a link that a person gives, see the open questions.
- **A recipe is imported from a web page** that a person chose or gave the
  address of. The text of a recipe can be pasted too, for a site that
  refuses.

### The first sources

| Source | At first | Why |
|---|---|---|
| Cooklang Federation | On, no key | Public recipes, with the equipment marked in each step. The licence differs for each recipe |
| Wikibooks Cookbook | On, no key | Open recipes that may be kept |
| TheMealDB, Spoonacular, Tiny Plates | Off, until an admin enters the household's own key | More recipes. The key is kept in the [vault](../server/vault.md) |

A new service is a small part of its own, so that more can be added later.

### Saving

- **A person can save every recipe,** whichever source it came from, also
  when the terms of a service forbid it.
- **Heem saves from the original page first,** when the service names the
  website a recipe came from. When that page cannot be read, or lacks the
  ingredients or the steps, it saves what the service gave.
- **The service's own website is not read,** only its answers. TheMealDB
  forbids it, and its answers may be copied.
- **The admin page says what a service forbids,** next to the field for its
  key: "This service does not allow recipes to be kept. It may close your
  key." So the household knows it before it switches the service on.
- The source, its link and its licence are kept and shown with the recipe,
  also in a file that is sent to somebody. A changed recipe says that it was
  changed, as the licence of Wikibooks asks.
- Heem publishes no imported recipe. A person can send one to somebody as
  [a file](kitchen.md#sending-a-recipe-to-somebody), which names the source
  and its link.

### Reading a page

- **The server opens public web addresses only.** It checks the address it
  really connects to, at the moment it connects and again after each
  redirect, and limits size and time. The same holds for a picture.
- It sends no cookies, no key of a service and nothing about the person.
- **Everything from outside marks the turn:** a page, an answer of a recipe
  service, and pasted text. See
  [safety in a home](../harness/tools.md#safety-in-a-home).

## What was checked

Checked on 31 December 2026.

### Recipe services

| Service | Cost | Recipes | Equipment | What its terms say about keeping a recipe |
|---|---|---|---|---|
| [Cooklang Federation](https://github.com/cooklang/federation) | Free, no key. It can also run at home | 8,522 from 130 feeds | **Marked in the recipe,** and in tags such as "smoker" and "oven" | No terms are stated. Each recipe belongs to its author |
| [Wikibooks Cookbook](https://en.wikibooks.org/wiki/Category:Recipes) | Free, no key | About 3,800 pages | In the text | Allowed (CC BY-SA), with the source named |
| [TheMealDB](https://www.themealdb.com/terms_of_use.php) | A free test key for development. An app in an app store needs a paid key, paid once | 793, by another service's count | In the text | Allowed to copy and change. Its own artwork needs its name |
| [Spoonacular](https://spoonacular.com/food-api/terms) | Free for 50 points a day, then from $29 a month | 5,000 or more | **Can be searched by it** | Forbidden, except the id, the title and the address of the picture |
| [Tiny Plates](https://www.tinyplates.dev/terms) | Free for 50 requests a day, then from $5 a month | 12,000 or more, with allergens | **[In a field of its own](https://www.tinyplates.dev/docs/recipe-object)** | For some weeks, not forever |

Left out:

- [FatSecret](https://platform.fatsecret.com/terms): 19,000 recipes or more,
  but it does not allow an app that runs only on a home network, unless it
  agrees in writing.
- [Edamam](https://developer.edamam.com/edamam-recipe-api): below $399 a
  month it gives no steps.
- API Ninjas: from $59 a month, and the free plan is for trying only.
- BigOven: from $99 a month.
- Foodashi: not open yet, and its recipes are written by AI.
- [Open Recipe Corpus](https://github.com/Rippy1911/open-recipe-corpus):
  its English is translated from Polish by a machine, and it had nothing
  for "smoked chicken".

### What Cooklang gave

| Search | Recipes found |
|---|---|
| smoked | 357 |
| deep fry | 169 |
| air fryer | 113 |
| ribs | 80 |
| chicken wings | 28 |
| brisket | 15 |
| smoker | 13 |
| chicken nibbles, pavlova | 0 |

- **Words differ by country.** "Chicken nibbles" gives nothing, and "chicken
  wings" gives 28. So the assistant searches with other words too when a
  search gives little.
- The number is how many match the words, not how many are good.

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
- **Only 1 of the 9 that were tested named the equipment.** For the others
  it has to be read from the title and the steps, and a person can correct
  it.
- **"Blocks AI" is read from `robots.txt`,** by the names of eight known
  crawlers. It says what a site wants, not what its terms say.

## Open questions

- "Skip these websites for now": does that hold for a link that a person
  gives too?
  Reading: yes. Heem says that the site blocks AI readers, and asks to
  paste the text of the recipe.
- The owner answered the proposal for the recipe sources with two changes:
  saving is always possible, and more services. Is the rest agreed?
  Reading: yes, how the sources are searched and how a page is read.
