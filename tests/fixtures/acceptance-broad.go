// named Go comment 😀
package sample
import (
  "fmt"
  alias "strings"
)
var first, second string
type Box[T ~string] interface { Map(func(T) T) T }
type Store[T ~string] struct { Value T; Tags []string }
func (s Store[T]) Map(f func(T) T) T {
  for i := 0; i < 2; i++ { if i == 1 { return f(s.Value) } }
  switch s.Value { default: return f(s.Value) }
}
func main() { fmt.Println(Store[string]{Value: "same", Tags: []string{"same", "same"}}) }
