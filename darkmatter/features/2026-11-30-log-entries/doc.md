# Handlers

## Registration

Error handlers get registered into a **handler stack** in one of the following ways:

1. as a part of Claudine **configuration** (user scoped and repo scoped)
2. defined in the **lifecycle hooks** of a Markdown document or in a YAML sequence document

#### Config Based Registration


#### Lifecycle Hook Based Registration

the Frontmatter of prompt documents as a part of any lifecycle event although in most cases using the `initialize` lifecycle event probably makes the most sense.

```yaml
initialize: 
	- handle: "agent/plan-capped"
	  switch-agent: "claude/opus"
```

- every handler targets a specific error with the `handle` action and by identifying the error being handled by it's `type` and `subtype` classification


### Adding Context

You can set additional "state" for an error using the `with` action:

```yaml
initialize:
	- handle: "agent/plan-capped"
	  switch-agent: "claude/opus"
	  with:
		  iteration: 4
		  description: "this prompt tried it's best but it's best wasn't good enough"
```

- this metadata is any key/values you want to add
- all metadata will be added to the Claudine logs:
	- added in the `metadata` property of the session log entry
- but for it to actually be incorporated into error messages or _handler_ messages we will need a clearly specified schema of known properties:

```yaml
kind: schema
types: 
	handler:
		handle: event(required) -> the event being handled
		with: 
			cause: "string -> if you have additional information about why an error occurred you can add it here and it will be incorporated into the error reporting"
			reason: "string -> if you want to say more about why or how the handler was used you can add it here and it will be incorporated into the handler reporting"
			"<string>": "unknown -> all other key values are allowed but will not be incorporated into error or handler logging. " 
```


### Conditional Handlers

- handlers can be made _conditional_ by adding a `when` expression:

```yaml
initialize:
	- handle: "agent/plan-capped/weekly"
	  when: "ctx.dow == 'Monday'"
	  switch-agent: "claude/opus"
```

- any specific error (identified by `type`/`subtype` classification) can only be _handled_ by one handler
- however -- _due to conditional handlers_ -- we can allow

> **Note:** 
> 
> - even when an error is _handled_ the error is logged to an interactive session in Claudine, 
> - the _handling_ is also logged


## The Handler Stack

- The **handler stack** is ordered from highest priority to lowest priority where _priority_ is purely a function of time:
	- the most recently registered item is the highest priority
- Items only come off the stack when:
	- the `remove-handler` action is used, or
	- an _intrinsic handler_ was added (see [Intrinsic Handlers section](#intrinsic-handlers)) and it's going out of scope
- The loading order for the stack is:
	- **User Scoped** configuration
	- **Repo Scoped** configuration
	- Lifecycle Events:
		- `initialize`
		- `start`/`blocked`
		- `success`/`failure`
		- `finalize` (always the highest priority _but_ it only comes into scope at the very end)

When an error occurs, the handler stack (at that point in time) is evaluated from _most recent_ to _least recent_ looking for a match where a "match" is:

- must match the error `type`/`subtype`
- must match the `when` condition (if expressed)

The first match is the handler that is used and if there are no matches then the error is returned and execution is stopped.

## Intrinsic Handlers

There are a few cases in which _intrinsic handlers_ are added to the handler stack but unlike the other handlers, these are items are block scoped and will be taken off the stack 

### Fail Fast

Sequences and groups defined in YAML allow for a `fail-fast` property to be set (the default value is `true`) and if this property is set to `false` then that introduces an intrinsic error handler because the user is expressing that _even if one of my tasks fails ... I want to make sure all tasks complete_. 

- note that the handler stack and it's priorities do not change
- that means if you want to _handle_ a certain tasks failure then you can register it after getting into the intrinsic block; this means that:
	- your registered handler will be higher priority than the intrinsic handler for the error types you want to handle
	- but the intrinsic handler will handle ALL errors as a fallback
### Missing Required Parameters

If a caller from an interactive prompt calls without providing some of the required parameters then we will catch that and handle it by asking for these. Today this is a "special case" but as soon as we introduce the **interview** feature this should be recoded as simply an intrinsic handler (which is how it behaves today). 
## Handler Actions

All of the following _handler actions_ are the traditional way you'll complete your handler block:

- only **one** handler action (0:1) is allowed per `handle` block
- every one of these _handler actions_ are considered **flow control** directives
### Switch Agent

In the prior examples we used the `switch-agent` action which will switch to a different agent/model combination when the handler is activated. This action is probably most commonly used as a way to handle errors like `agent/cap/*` _or_ `agent/auth/*`events where an agent has been capped or isn't logged in and you want to handle this by just switching it to another agent.

The `switch-agent` is a union type that provides both a shorthand and long form signature:

- the *shorthand* version is to simply point directly at:
	- an agent (e.g., `claude`)
		- because a model isn't specified this handler will determine that for you
		- we will have a mapping table built into Claudine that will map similarly intelligent models across agents
			- this mapping table is not intended to be all inclusive so it will only match some of the time (for the more popular models)
		- if the mapping table doesn't have a match then we will fallback to using the "default model" for the agent chosen
	- an agent/model combo (e.g., `claude/opus`)
	- in the near future you could also use a **stack** (aka., a defined list of agent/models grouped together)

		```yaml
		initialize:
			- handle: "type/subtype"
			  switch-agent: "smart" # referencing a stack named "smart"
		```

	- the last _shorthand_ variant is simply to add the value `true` but this ONLY works if the `agent` Frontmatter property is set to either:
		- an array of `agent` or `agent`/`model` definitions
		- a **stack** (note again, that this feature has not yet landed but will soon)

- the _long form_ version looks like:

	```yaml
	initialize:
		- handle
			agent: "claude/opus"
	```

	The example above doesn't show any additional utility from the short form version 


### Wait

This directive will wait until a set time or for a set duration. This is another 
### Flow Control Directives

- `retry`, `resume`, `skip`


## The `remove-handler` Function

If you have an error handler that you register early on in the pipeline, you _can_ remove it from the handler stack later in the pipeline. This isn't done all that often but this functionality is effectively what _intrinsic_ handlers use to add and remove items from the handler stack and can be useful in some advanced cases.

The key requirement for being able to remove a handler is to make sure the handler has been given an `id`:

```
$schema:
	foo: string(required)
	bar: string(required)
initialize:
	- handle: "parameters/missing/required"
	  id: missing-params
	  with:
		  foo: "foo"
		  bar: "bar"
	  retry: 1
start:
	- remove-handler: "missing-params"
```

In this example we've added a handler that will trigger when any _required_ parameters are missing:

- it sets `foo` and `bar`, which are the only _required_ parameters and then retries the prompt once
- by the time this prompt get's to the `start` lifecycle though we want to remove it from the stack
	- this is done 
## Handlers with no Handler Actions

It is possible that you add a `handle` block but do not add _any_ handler actions. It's not common but it is possible, and the reasons for doing this include:

- 


## Examples
