---
$schema:
    - spec: file(required;eager;match(**/*spec*.md)) -> the specification file that is the basis of the review
    - plan: "file(required;eager;match(**/*plan*.md)) -> the plan file who's implementation you want to review"
    - review: "file(required;eager;match(**/*review*.md)) -> the review file who's findings have now been implemented"
agent: codex
model: gpt-6.2-sol
yolo: true
description: |-
    This prompt can be used to perform a variety of review _types_. The specific type of
    review is determined by the parameters the user passes in and the frontmatter state
    of files in the filesystem.

    1. **Spec Review**

        - pass in a `spec` parameter to a valid specification file
        - the spec review runs when the spec's `implemented` property is **false**, or when the spec has no `implemented` property and its `reviewed` property is not **true**
        - a spec that was already reviewed but is not yet implemented is reviewed again
        - a spec review will make _inline_ changes to the spec file (versus writing a separate review file)
    
    2. **Review of the Implementation of a Spec**

        - pass in a `spec` parameter after implementing the spec to have the implementation reviewed relative to what the _spec_ specified
        - **Note:** the spec's `implemented` property must be set to **true**; a spec with no `implemented` property qualifies when `reviewed` is **true**
        - a spec with both `implemented` and `ready` set to **true** is not reviewed again: the run reports that and fails with `review-of-production-ready-spec`
    
    3. **Review of the Implementation of Review Findings**

        - pass in a `review` file reference to a review who's findings you have now implemented
        - the review will create a review _iteration_ with findings focused on what left to be done the original review finding and/or any additional new findings
initialize:
    - when: "spec && frontmatter(spec, 'implemented') == true && frontmatter(spec, 'ready') == true"
      then:
          - info: "`{{parent_dir(spec)}}` is already implemented and its last review found it ready for production; there is nothing left to review"
          - error: "review-of-production-ready-spec"
    # `reviewed` alone says the spec was reviewed, not that code exists; it
    # stands in for `implemented` only on older specs that lack the property.
    - when: "spec && ( frontmatter(spec, 'implemented') == true || ( is_null(frontmatter(spec, 'implemented')) && frontmatter(spec, 'reviewed') == true ) )"
      then:
          - proxy: "./_reviews/feature-review.md"
    - when: "spec"
      then:
          - proxy: "./_reviews/review-spec-inline.md"
    - when: "plan && file_exists(dirname(absolute(plan)) + '/' + replace(basename(plan),'plan','spec'))"
      then:
          - proxy: "./_reviews/feature-review.md"
    - when: "plan"
      then:
          - proxy: "./_reviews/review-implementation.md"
    - when: "review"
      then:
          - proxy: "./_reviews/suggestion-review.md"
    - warn: "using the parameters passed in, we found no match for a review type!"
    - stop

finalize:
    - when: "spec && !file_exists(spec)"
      then:
        - warn: |-
                The `spec` path did not resolve to a file. Relative paths resolve from the directory you
                launched from, so double-check the path from there (shell completions can help). Also note
                that completed fixes/features are moved into a `_completed/` subdirectory.
---

You asked for a review but didn't pass in the right parameters to get proxied to
the right prompt. 

- when the correct parameters are passed this prompt will _proxy_ to the appropriate review prompt.
