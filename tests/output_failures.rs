use std::io::{self, Write};
use trellis::{Error, Language, TextMode, emit};

struct FailingWriter {
    bytes: Vec<u8>,
    remaining: usize,
    flush_fails: bool,
}
impl Write for FailingWriter {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "controlled write failure",
            ));
        }
        let count = self.remaining.min(input.len());
        self.bytes.extend_from_slice(&input[..count]);
        self.remaining -= count;
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.flush_fails {
            Err(io::Error::other("controlled flush failure"))
        } else {
            Ok(())
        }
    }
}

#[test]
fn partial_output_is_an_error_not_a_successful_graph() {
    for limit in [0, 1, 200, 1000] {
        let mut writer = FailingWriter {
            bytes: Vec::new(),
            remaining: limit,
            flush_fails: false,
        };
        let result = emit(
            b"const s = 'value';",
            "urn:test:write",
            Language::TypeScript,
            TextMode::All,
            &mut writer,
        );
        assert!(matches!(result, Err(Error::Output(_))));
        assert_eq!(writer.bytes.len(), limit);
    }
}

#[test]
fn flush_failure_is_propagated_by_the_library() {
    let mut writer = FailingWriter {
        bytes: Vec::new(),
        remaining: usize::MAX,
        flush_fails: true,
    };
    let result = emit(
        b"package p\n",
        "urn:test:flush",
        Language::Go,
        TextMode::None,
        &mut writer,
    );
    assert!(matches!(result, Err(Error::Output(_))));
}
