//! Control of the bindings against the C headers. The Rust sources are parsed and turned into C redeclarations and
//! `_Static_assert`s: GCC refuses a redeclaration whose types differ. Any item not understood here is an error, so
//! that no declaration can be skipped in silence.

use std::fmt::Write;
use syn::{Expr, Fields, ForeignItem, Item, Lit, Pat, ReturnType, Type};

type Result<T> = std::result::Result<T, String>;

/// Generated checks: C source, and Rust assertions with the same numbers.
#[derive(Default)]
pub struct Checks {
    pub c: String,
    pub rust: String,
    /// Declarations checked: functions, variables, structures, enumerations, constants.
    pub count: usize,
}

struct Field<'a> {
    name: String,
    offset: usize,
    ty: &'a Type,
}

/// Size and alignment for GCC m68k: nothing is aligned on more than 2 bytes.
fn size(ty: &Type) -> Result<(usize, usize)> {
    match ty {
        Type::Ptr(_) | Type::Reference(_) => Ok((4, 2)),
        _ => match name(ty)?.as_str() {
            "u8" | "i8" => Ok((1, 1)),
            "u16" | "i16" => Ok((2, 2)),
            "u32" | "i32" => Ok((4, 2)),
            other => Err(format!("taille de {other} inconnue")),
        },
    }
}

fn name(ty: &Type) -> Result<String> {
    match ty {
        Type::Path(p) if p.qself.is_none() => match p.path.get_ident() {
            Some(i) => Ok(i.to_string()),
            None => Err("type à chemin composé non géré".into()),
        },
        _ => Err("forme de type non gérée".into()),
    }
}

/// C type wrapped around `inner` (empty, or the name of a parameter or function).
fn c_type(ty: &Type, inner: &str) -> Result<String> {
    Ok(match ty {
        Type::Ptr(p) => {
            let target = c_type(&p.elem, &format!("*{inner}"))?;
            if p.const_token.is_some() {
                format!("const {target}")
            } else {
                target
            }
        }
        Type::Reference(r) if r.mutability.is_none() => {
            format!("const {}", c_type(&r.elem, &format!("*{inner}"))?)
        }
        Type::BareFn(f) => {
            let args: Result<Vec<_>> = f.inputs.iter().map(|a| c_type(&a.ty, "")).collect();
            let inner = format!("(*{inner})({})", list(args?));
            returned(&f.output, &inner)?
        }
        _ => {
            let c = match name(ty)?.as_str() {
                "i8" => "s8".to_string(),
                "i16" => "s16".to_string(),
                "i32" => "s32".to_string(),
                "AddrU16" => return Ok(format!("const u16 *{inner}")),
                "bool" | "usize" | "isize" | "u64" | "i64" => {
                    return Err(format!("{} interdit à la frontière", name(ty)?));
                }
                other => other.to_string(),
            };
            format!("{c} {inner}")
        }
    })
}

fn list(args: Vec<String>) -> String {
    if args.is_empty() {
        "void".into()
    } else {
        args.join(", ")
    }
}

fn returned(output: &ReturnType, inner: &str) -> Result<String> {
    match output {
        ReturnType::Default => Ok(format!("void {inner}")),
        ReturnType::Type(_, ty) if matches!(**ty, Type::Ptr(_) | Type::Reference(_)) => {
            Err("type de retour pointeur interdit (ADR 0003)".into())
        }
        ReturnType::Type(_, ty) => c_type(ty, inner),
    }
}

impl Checks {
    fn signature(&mut self, sig: &syn::Signature) -> Result<()> {
        let args: Result<Vec<_>> = sig
            .inputs
            .iter()
            .map(|a| match a {
                syn::FnArg::Typed(t) if matches!(*t.pat, Pat::Ident(_)) => c_type(&t.ty, ""),
                _ => Err("argument non géré".into()),
            })
            .collect();
        let decl = args
            .and_then(|a| returned(&sig.output, &format!("{}({})", sig.ident, list(a))))
            .map_err(|e| format!("{} : {e}", sig.ident))?;
        let _ = writeln!(self.c, "extern {decl};");
        self.count += 1;
        Ok(())
    }

    fn structure(&mut self, s: &syn::ItemStruct) -> Result<()> {
        let c = s.ident.to_string();
        let Fields::Named(fields) = &s.fields else {
            return Err(format!("{c} : structure sans champs nommés"));
        };
        let mut at = 0;
        let mut all = Vec::new();
        for f in &fields.named {
            let (len, align) = size(&f.ty)?;
            at = usize::next_multiple_of(at, align);
            let name = f
                .ident
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            all.push(Field {
                name,
                offset: at,
                ty: &f.ty,
            });
            at += len;
        }
        let total = at.next_multiple_of(2);
        let _ = writeln!(self.c, "_Static_assert(sizeof({c}) == {total}, \"{c}\");");
        let _ = writeln!(
            self.rust,
            "const _: () = assert!(size_of::<{c}>() == {total});"
        );
        for Field { name, offset, ty } in all {
            let _ = writeln!(
                self.c,
                "_Static_assert(__builtin_offsetof({c}, {name}) == {offset}, \"{c}.{name}\");"
            );
            let _ = writeln!(
                self.rust,
                "const _: () = assert!(core::mem::offset_of!({c}, {name}) == {offset});"
            );
            // SGDK does not say `const` for the data of the resources, which Rust does: compared without it.
            let (value, ty) = match ty {
                Type::Ptr(p) => (format!("*(({c} *)0)->{name}"), c_type(&p.elem, "")?),
                Type::Reference(r) => (format!("*(({c} *)0)->{name}"), c_type(&r.elem, "")?),
                ty => (format!("(({c} *)0)->{name}"), c_type(ty, "")?),
            };
            let _ = writeln!(
                self.c,
                "_Static_assert(__builtin_types_compatible_p(__typeof__({value}), {ty}), \"{c}.{name}\");"
            );
        }
        self.count += 1;
        Ok(())
    }

    fn enumeration(&mut self, e: &syn::ItemEnum) -> Result<()> {
        let c = &e.ident;
        let repr = e.attrs.iter().find_map(|a| {
            a.path()
                .is_ident("repr")
                .then(|| a.parse_args::<syn::Ident>())
        });
        let signed = match repr {
            Some(Ok(i)) if i == "u32" => 0,
            Some(Ok(i)) if i == "i32" => 1,
            _ => return Err(format!("{c} : repr(u32) ou repr(i32) attendu")),
        };
        let _ = writeln!(
            self.c,
            "_Static_assert(sizeof({c}) == 4 && (({c})-1 < 0) == {signed}, \"{c}\");"
        );
        for v in &e.variants {
            let Some((_, value)) = &v.discriminant else {
                return Err(format!("{c}::{} : valeur explicite attendue", v.ident));
            };
            self.constant(&v.ident.to_string(), value)?;
        }
        self.count += 1;
        Ok(())
    }

    fn constant(&mut self, name: &str, value: &Expr) -> Result<()> {
        let Expr::Lit(syn::ExprLit {
            lit: Lit::Int(i), ..
        }) = value
        else {
            return Err(format!("{name} : valeur littérale attendue"));
        };
        let value: u32 = i.base10_parse().map_err(|e| format!("{name} : {e}"))?;
        let _ = writeln!(self.c, "_Static_assert(({name}) == {value}, \"{name}\");");
        Ok(())
    }

    /// Declarations of C items: only the forms used by `ffi.rs` and `c_api.rs`.
    pub fn declarations(&mut self, source: &str) -> Result<()> {
        for item in syn::parse_file(source).map_err(|e| e.to_string())?.items {
            match &item {
                Item::Struct(s) => self.structure(s)?,
                Item::Enum(e) => self.enumeration(e)?,
                Item::Type(t) if t.ident == "AddrU16" && name(&t.ty)? == "u32" => {}
                Item::ForeignMod(m) => {
                    for item in &m.items {
                        match item {
                            ForeignItem::Fn(f) => self.signature(&f.sig)?,
                            ForeignItem::Static(s) => {
                                let mutable = matches!(s.mutability, syn::StaticMutability::Mut(_));
                                let inner = if mutable { "" } else { "const " };
                                let decl = c_type(&s.ty, &format!("{inner}{}", s.ident))?;
                                let _ = writeln!(self.c, "extern {decl};");
                                self.count += 1;
                            }
                            _ => return Err("déclaration externe non gérée".into()),
                        }
                    }
                }
                _ => {
                    return Err("élément non géré dans un fichier de déclarations".into());
                }
            }
        }
        Ok(())
    }

    /// Constants named like their C macro. Functions are left out: the bench runs them against the C macros.
    pub fn constants(&mut self, source: &str) -> Result<()> {
        for item in syn::parse_file(source).map_err(|e| e.to_string())?.items {
            match &item {
                Item::Const(c) => {
                    self.constant(&c.ident.to_string(), &c.expr)?;
                    self.count += 1;
                }
                Item::Fn(_) => {}
                _ => return Err("élément non géré dans macros.rs".into()),
            }
        }
        Ok(())
    }

    /// Exported functions (`no_mangle`) of a Rust source.
    pub fn exports(&mut self, source: &str) -> Result<()> {
        for item in syn::parse_file(source).map_err(|e| e.to_string())?.items {
            if let Item::Fn(f) = &item
                && f.sig.abi.is_some()
                && matches!(f.vis, syn::Visibility::Public(_))
            {
                self.signature(&f.sig)?;
            }
        }
        Ok(())
    }
}

/// Rust declarations of the resources, from the headers written by rescomp: five forms of line, any other fails.
pub fn resources(header: &str, out: &mut String) -> Result<usize> {
    let mut count = 0;
    for line in header.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("ligne de rescomp non gérée : {line}");
        let decl = line
            .strip_prefix("extern const ")
            .and_then(|l| l.strip_suffix(';'))
            .ok_or_else(bad)?;
        let (ty, name) = decl.split_once(' ').ok_or_else(bad)?;
        let (name, ty) = match (ty, name.split_once('[')) {
            ("Image" | "TileSet" | "Palette", None) => (name, ty.to_string()),
            ("u8", Some((name, len))) => {
                let len: u32 = len
                    .strip_suffix(']')
                    .and_then(|n| n.parse().ok())
                    .ok_or_else(bad)?;
                (name, format!("[u8; {len}]"))
            }
            _ => return Err(bad()),
        };
        let _ = writeln!(out, "    pub safe static {name}: {ty};");
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declarations(source: &str) -> Result<Checks> {
        let mut checks = Checks::default();
        checks.declarations(source).map(|()| checks)
    }

    #[test]
    fn functions_become_prototypes() {
        let c = declarations(
            "unsafe extern \"C\" { pub fn f(a: *const u16, b: u8, c: *mut u32) -> u16; pub fn g(); \
             pub fn h(cb: extern \"C\" fn(u16, i8) -> u16) -> AddrU16; \
             pub static p: *const u16; pub static mut m: u16; }",
        )
        .unwrap()
        .c;
        let c: String = c.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            c,
            "extern u16 f(const u16 *, u8 , u32 *); extern void g(void); \
             extern const u16 *h(u16 (*)(u16 , s8 )); extern const u16 *const p; extern u16 m;"
        );
    }

    #[test]
    fn structures_get_the_same_offsets_on_both_sides() {
        let checks = declarations("pub struct S { a: u8, b: u32, c: *const u16, d: u8 }").unwrap();
        for part in ["sizeof(S) == 12", "S, b) == 2", "S, c) == 6", "S, d) == 10"] {
            assert!(checks.c.contains(part), "{part} : {}", checks.c);
        }
        assert!(checks.rust.contains("S, c) == 6"));
    }

    #[test]
    fn what_is_not_understood_is_refused() {
        for source in [
            "unsafe extern \"C\" { fn f() -> *const u16; }",
            "unsafe extern \"C\" { fn f() -> bool; }",
            "unsafe extern \"C\" { fn f(a: u16, ...); type T; }",
            "fn f() {}",
            "pub enum E { A = 0 }",
        ] {
            assert!(declarations(source).is_err(), "{source}");
        }
    }

    #[test]
    fn resources_have_five_forms() {
        let mut out = String::new();
        let header = "#ifndef X\n\nextern const Image a;\nextern const u8 b[12];\n#endif";
        assert_eq!(resources(header, &mut out), Ok(2));
        assert!(out.contains("static b: [u8; 12];"));
        assert!(resources("extern const Sprite s;", &mut out).is_err());
    }
}
