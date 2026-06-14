# ServePipe

A simple http server providing the content of stdin:
View the output of a command in a web browser without using temporary files.

## Example

```sh
echo "Hello, world" | servepipe text/plaintext 
```

Use `servepipe --help` for a list of available options.
