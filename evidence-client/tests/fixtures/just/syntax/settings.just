shell-name := "bash"

set dotenv-load
set dotenv-filename := ".env." + shell-name
set export := false
set fallback := true
set ignore-comments
set positional-arguments := true
set quiet
set shell := [shell-name, "-c"]
set windows-shell := ["powershell.exe", "-Command"]
set tempdir := "/tmp"
set working-directory := "sub"

unexport SECRET

export VISIBLE := "1"

set-up:
    # dropped by ignore-comments
    echo up
