# GTM APIs

The APIs whose name holds email:

{{#datacircle apis email}}

The three best plans for an email finder API:

{{#datacircle best email-finder limit=3}}

The same, by the API's name, with other columns:

{{#datacircle best "Employee email" limit=3 columns=provider,plan,score,latencyMs}}

Apollo's email finder plans, the cheapest first:

{{#datacircle plans apollo api=email-finder sort=price limit=5}}

Bright Data's ranks:

{{#datacircle provider bright-data}}

To show a directive as text, put a backslash before it: \{{#datacircle best email-finder}}
