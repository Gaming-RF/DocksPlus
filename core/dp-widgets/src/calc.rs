//! Calculator for the dock's Calculator tile: + - * / % ^, brackets, sqrt sin cos tan ln log abs, pi and e.

/// Evaluates an expression; Err says what is wrong.
pub fn eval(src: &str) -> Result<f64, String> {
    let toks = lex(src)?;
    let mut p = Parser { toks, at: 0 };
    let v = p.sum()?;
    if p.at != p.toks.len() {
        return Err("unexpected text at the end".into());
    }
    if v.is_finite() {
        Ok(v)
    } else {
        Err("no finite answer".into())
    }
}

/// 0.30000000000000004 -> "0.3"; 1e21 stays scientific.
pub fn show(v: f64) -> String {
    if v.abs() < 1e-12 {
        return "0".into(); // rounding noise, e.g. sin(pi)
    }
    if v.abs() >= 1e15 || (v != 0.0 && v.abs() < 1e-9) {
        return format!("{v:e}");
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Word(String),
    Op(char),
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let mut out = vec![];
    let cs: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let s = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.' || cs[i] == '_') {
                i += 1;
            }
            let t: String = cs[s..i].iter().filter(|c| **c != '_').collect();
            out.push(Tok::Num(t.parse().map_err(|_| format!("bad number {t}"))?));
        } else if c.is_alphabetic() {
            let s = i;
            while i < cs.len() && cs[i].is_alphanumeric() {
                i += 1;
            }
            out.push(Tok::Word(
                cs[s..i].iter().collect::<String>().to_lowercase(),
            ));
        } else if "+-*/%^()×÷".contains(c) {
            out.push(Tok::Op(match c {
                '×' => '*',
                '÷' => '/',
                c => c,
            }));
            i += 1;
        } else {
            return Err(format!("unknown sign {c}"));
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.product()?;
            } else if self.eat('-') {
                v -= self.product()?;
            } else {
                return Ok(v);
            }
        }
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut v = self.power()?;
        loop {
            if self.eat('*') {
                v *= self.power()?;
            } else if self.eat('/') {
                let d = self.power()?;
                if d == 0.0 {
                    return Err("division by zero".into());
                }
                v /= d;
            } else if self.eat('%') {
                v %= self.power()?;
            } else {
                return Ok(v);
            }
        }
    }

    /// Right-associative; binds tighter than a leading minus (-2^2 = -4).
    fn power(&mut self) -> Result<f64, String> {
        if self.eat('-') {
            return Ok(-self.power()?);
        }
        if self.eat('+') {
            return self.power();
        }
        let base = self.atom()?;
        if self.eat('^') {
            return Ok(base.powf(self.power()?));
        }
        Ok(base)
    }

    fn atom(&mut self) -> Result<f64, String> {
        match self.toks.get(self.at).cloned() {
            Some(Tok::Num(n)) => {
                self.at += 1;
                Ok(n)
            }
            Some(Tok::Op('(')) => {
                self.at += 1;
                let v = self.sum()?;
                if !self.eat(')') {
                    return Err("missing )".into());
                }
                Ok(v)
            }
            Some(Tok::Word(w)) => {
                self.at += 1;
                match w.as_str() {
                    "pi" => Ok(std::f64::consts::PI),
                    "e" => Ok(std::f64::consts::E),
                    f => {
                        let x = self.atom()?;
                        Ok(match f {
                            "sqrt" => x.sqrt(),
                            "sin" => x.sin(),
                            "cos" => x.cos(),
                            "tan" => x.tan(),
                            "ln" => x.ln(),
                            "log" => x.log10(),
                            "abs" => x.abs(),
                            _ => return Err(format!("unknown word {f}")),
                        })
                    }
                }
            }
            _ => Err("expected a number".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        assert_eq!(eval("1 + 2 * 3").unwrap(), 7.0);
        assert_eq!(eval("(1+2)*3").unwrap(), 9.0);
        assert_eq!(eval("-2^2").unwrap(), -4.0);
        assert_eq!(eval("2^3^2").unwrap(), 512.0);
        assert_eq!(eval("10 % 4 + sqrt 16").unwrap(), 6.0);
        assert_eq!(show(eval("0.1+0.2").unwrap()), "0.3");
        assert_eq!(show(eval("1_000 × 3 ÷ 4").unwrap()), "750");
        assert!(
            eval("1/0").is_err()
                && eval("2 +").is_err()
                && eval("(1").is_err()
                && eval("x").is_err()
        );
        assert_eq!(show(eval("sin(pi)").unwrap()), "0");
    }
}
