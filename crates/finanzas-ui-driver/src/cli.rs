pub mod step;

pub struct Cli<'a> {
    pub width: u32,
    pub steps: &'a [&'a str],
}

impl<'a> Cli<'a> {
    pub fn parse(args: &'a [&'a str]) -> Result<Self, &'static str> {
        let (width, steps) = match args {
            ["--width", value, rest @ ..] => (value.parse().map_err(|_| "ancho inválido")?, rest),
            _ => (1280, args),
        };
        if width == 0 || steps.is_empty() {
            return Err("se requiere ancho positivo y pasos o --interactive");
        }
        let steps = if steps == ["--interactive"] {
            &[]
        } else {
            steps
        };
        Ok(Self { width, steps })
    }
}

pub fn split(line: &str) -> Result<Vec<String>, &'static str> {
    shlex::split(line).ok_or("comillas inválidas")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn admite_ambos_modos() {
        assert_eq!(
            split("expect 'dos palabras'").unwrap(),
            ["expect", "dos palabras"]
        );
        assert!(split("click '").is_err());
        let cli = Cli::parse(&["--width", "640", "goto", "inicio"]).unwrap();
        assert_eq!(cli.width, 640);
        assert_eq!(cli.steps, ["goto", "inicio"]);
        let cli = Cli::parse(&["--interactive"]).unwrap();
        assert_eq!(cli.width, 1280);
        assert!(cli.steps.is_empty());
        for width in ["0", "-1", "abc"] {
            assert!(Cli::parse(&["--width", width, "--interactive"]).is_err());
        }
    }

    proptest! {
        #[test]
        fn conserva_el_ancho(width in 1u32..) {
            let value = width.to_string();
            prop_assert_eq!(Cli::parse(&["--width",&value,"--interactive"]).unwrap().width,width);
        }
    }
}
