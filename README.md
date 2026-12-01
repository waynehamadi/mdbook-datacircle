# Datacircle for mdBook

Find the best GTM APIs. We benchmark all the GTM APIs and we put the results on our website: https://datacircle.dev

This mdBook preprocessor puts tables from Datacircle's open API, https://api.datacircle.dev/v1, in your book. You need no key and no account. The preprocessor makes the tables each time the book builds. The tables show the latest scores and prices. The preprocessor works with mdBook 0.4 and 0.5.

| Directive | Table | Call |
| --- | --- | --- |
| `{{#datacircle apis [words]}}` | Every GTM API on Datacircle. Add words to keep the APIs with those words in the name. Each row shows the API's number of plans, number of providers and best plan | `GET /apis` |
| `{{#datacircle best <api>}}` | One API's plans, sorted by score out of 100, best first. Each row shows the plan's rank and price per 1,000 | `GET /apis/{slug}/best` |
| `{{#datacircle plans [words]}}` | Plans that match a provider or plan name, on all APIs or on one API | `GET /plans` |
| `{{#datacircle provider <provider>}}` | The APIs a provider sells. Each row shows the provider's rank and best plan on the API | `GET /providers/{slug}` |

## Install

```sh
cargo install --git https://github.com/waynehamadi/mdbook-datacircle --tag v0.1.0 --locked
```

Add the preprocessor to your `book.toml`:

```toml
[preprocessor.datacircle]
```

mdBook runs the preprocessor on `mdbook build` and `mdbook serve`.

## Put a table in a chapter

Write each directive on a separate line:

```md
The three best plans for an email finder API:

{{#datacircle best email-finder limit=3}}
```

The book shows a table instead of the directive. Under the table, a line says "Source: Datacircle" and links to the table's page on datacircle.dev.

More directives:

```md
The APIs whose name holds email:
{{#datacircle apis email}}

The same API by name, with other columns:
{{#datacircle best "Employee email" limit=3 columns=provider,plan,score,latencyMs}}

Apollo's email finder plans, the cheapest first:
{{#datacircle plans apollo api=email-finder sort=price limit=5}}

The APIs where Bright Data has plans, with Bright Data's rank on each API:
{{#datacircle provider bright-data}}
```

Give an API or a provider by slug, like `email-finder` or `bright-data`, or by name, like `Employee email` or `Bright Data`. Put double quotes around a name with spaces, as in `api="Employee email"`. A name at the end of the directive needs no quotes.

`limit=` gives 1 to 50 plans. Without `limit=`, a table shows 10 plans. `plans` also takes `offset=10` to skip the first 10 plans. `plans` also takes `sort=score`, `sort=provider` or `sort=price`.

`columns=` picks the columns of `best` and `plans`. Give the names of the plan's fields, with commas and no spaces. Each plan has about 90 fields. We explain each field at https://datacircle.dev/fields. Without `columns=`, a table shows `rank`, `provider`, `plan`, `call`, `score`, `perThousand`, `notFoundPerThousand` and `billing`.

To show a directive as text, put a backslash before the directive: `\{{#datacircle best email-finder}}`.

## When a call fails

The API may refuse a directive, for example a directive with an unknown API name. Then the build stops. The error names the chapter and the directive, and gives the API's own words.

The build also stops when the preprocessor can't reach the API. To build the book anyway, add `on-error = "warn"`:

```toml
[preprocessor.datacircle]
on-error = "warn"
```

With this setting, the chapter shows a link to Datacircle instead of the table. mdBook prints a warning.

The API takes 60 calls a minute from one address. A build makes one call for each different directive. The API may ask the preprocessor to wait. The preprocessor then waits and tries the call once more.

## License

MIT. The data in the tables is Datacircle's, under CC BY 4.0. Each table has a credit line under the table.
