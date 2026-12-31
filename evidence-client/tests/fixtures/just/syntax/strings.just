set unstable

raw := 'a "quoted" \n is literal'
cooked := "tab\tnewline\nquote\"slash\\unicode\u{1F98A}"
joined-line := "one \
two"
raw-block := '''
    first
      second {{ not an expression }}
    third
'''
cooked-block := """
    first\tx
    second
"""
backtick := `echo "not run" # not a comment`
backtick-block := ```
    echo one
    echo two
```
expanded := x"no variables"
name := "world"
format := f"hello {{ name + f'{{ raw }}!' }} and {{{{ braces"
format-plain := f'no expression'

show:
    @echo {{ format }} '{{ cooked }}' "{{ '}}' + raw }}"
