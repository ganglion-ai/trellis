// Ordinary strings retain decoded values even with --text none.
function greet(name: string): string {
  const prefix = "Hello\n";
  const empty = '';
  return prefix + name;
}
