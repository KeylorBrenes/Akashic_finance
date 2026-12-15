#[derive(Debug, PartialEq)]
pub enum Step<'a> {
    Goto(&'a str),
    Click(&'a str),
    Fill(&'a str, &'a str),
    Press(&'a str),
    Select(&'a str, &'a str),
    Expect(&'a str),
    Absent(&'a str),
    Wait(u64),
    Shot(&'a str),
}

impl<'a> Step<'a> {
    pub fn parse(words: &[&'a str]) -> Result<Self, &'static str> {
        Ok(match words {
            ["goto", s] => Self::Goto(s),
            ["click", s] => Self::Click(s),
            ["fill", s, v] => Self::Fill(s, v),
            ["press", s] => Self::Press(s),
            ["select", s, v] => Self::Select(s, v),
            ["expect", s] => Self::Expect(s),
            ["absent", s] => Self::Absent(s),
            ["wait", ms] => Self::Wait(ms.parse().map_err(|_| "duración inválida")?),
            ["shot", s]
                if !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)) =>
            {
                Self::Shot(s)
            }
            _ => return Err("paso o argumentos inválidos"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Step;
    use super::Step::*;
    use proptest::prelude::*;

    #[test]
    fn reconoce_la_gramatica() {
        for (input, step) in [
            ("goto inicio", Goto("inicio")),
            ("click retry", Click("retry")),
            ("fill campo valor", Fill("campo", "valor")),
            ("press enter", Press("enter")),
            ("select lista a", Select("lista", "a")),
            ("expect texto", Expect("texto")),
            ("absent texto", Absent("texto")),
            ("wait 50", Wait(50)),
            ("shot vista", Shot("vista")),
        ] {
            let words: Vec<_> = input.split_whitespace().collect();
            assert_eq!(Step::parse(&words), Ok(step));
            assert!(Step::parse(&words[..words.len() - 1]).is_err());
        }
        for words in [
            ["otro", "x"],
            ["wait", "-1"],
            ["shot", "../x"],
            ["shot", r"..\x"],
        ] {
            assert!(Step::parse(&words).is_err());
        }
    }

    proptest! {
        #[test]
        fn cualquier_lista_se_procesa_sin_panico(words in proptest::collection::vec(".*",0..12)) {
            let _ = Step::parse(&words.iter().map(String::as_str).collect::<Vec<_>>());
        }
    }
}
