---
$schema:
    severity: enum(error,warn,info,handler;required)
    classification: |-
        enum(
            interpolate/undefined-value, interpolate/wrong-type, interpolate/etc,
            provider/weekly-cap,provider/5-hour-cap,provider/not-authenticated,
            expression/invalid-type,
            runtime/missing-required-props,
        ; required)
    type: string(required; generated) -> the TYPE of the classification
    subtype: string(required; generated) -> the SUBTYPE of the classification
    source: file -> the core file
    disposition: 
    category: enum(auth,cap,timeout,composition,document,vcs,io,config,usage,runaway,internal; required)
    origin: enum(provider,author,caller,environment,interval; required)
    detail: unknown
    is_transient: boolean(required)
    is_throttled: boolean(required)
    is_correctable: boolean(required)
    reset_at: datetime
    retry_after_ms: datetime
type: "{{ retain_until(classification, '/') }}"
subtype: "{{ trim_after(classification, '/') }}"
---

::block when="severity == 'warn'"
You messed up but at least you didn't mess up too bad.
::end-block
::block when="severity == 'error'"
Now you've done it! Go home. Don't collect $200.
::end-block
