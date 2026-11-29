use wf_mem::MemoryReader;

use crate::lua::LuaState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenScriptShape {
    Absent,
    Changed,
    Intact,
}

pub struct ScreenScript {
    pub(crate) function: &'static str,
    pub(crate) locals: &'static [&'static [&'static str]],
    pub(crate) global: Option<&'static str>,
}

impl ScreenScript {
    pub fn shape<R: MemoryReader + ?Sized>(
        &self,
        reader: &R,
        state: &LuaState,
    ) -> ScreenScriptShape {
        let Some(script) = state.cached_script(reader, self.function, &mut None) else {
            return ScreenScriptShape::Absent;
        };

        let locals = script.locals(reader);
        let locals_held = self.locals.iter().all(|fields| {
            locals.iter().any(|local| {
                fields
                    .iter()
                    .all(|field| local.field(reader, field).is_some())
            })
        });
        let global_held = self.global.is_none_or(|global| {
            state
                .cached_global_table(reader, global, &mut None)
                .is_some()
        });
        if locals_held && global_held {
            ScreenScriptShape::Intact
        } else {
            ScreenScriptShape::Changed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lua::tests::{Heap, located};

    const SCREEN: ScreenScript = ScreenScript {
        function: "OnOpened",
        locals: &[&["mList", "mClipName"]],
        global: Some("Choice"),
    };

    fn shape_of(locals: &[&[&str]], with_global: bool) -> ScreenScriptShape {
        let reader = Heap::with_scripts(|heap| {
            if with_global {
                let choice = heap.table(&[]);
                let choice = heap.table_field("Choice", choice);
                heap.shared.push(choice);
            }
            let locals: Vec<u64> = locals
                .iter()
                .map(|fields| {
                    let fields: Vec<_> = fields
                        .iter()
                        .map(|field| {
                            let list = heap.list(&[]);
                            heap.table_field(field, list)
                        })
                        .collect();
                    heap.table(&fields)
                })
                .collect();
            let opened = heap.function_field("OnOpened", &locals);
            vec![heap.table(&[opened])]
        });
        SCREEN.shape(&reader, &located(&reader))
    }

    #[test]
    fn intact_with_empty_lists() {
        assert_eq!(
            shape_of(&[&["mList", "mClipName"]], true),
            ScreenScriptShape::Intact
        );
    }

    #[test]
    fn changed_without_a_name() {
        assert_eq!(shape_of(&[&["mList"]], true), ScreenScriptShape::Changed);
        assert_eq!(
            shape_of(&[&["mList"], &["mClipName"]], true),
            ScreenScriptShape::Changed
        );
        assert_eq!(
            shape_of(&[&["mList", "mClipName"]], false),
            ScreenScriptShape::Changed
        );
    }

    #[test]
    fn absent_without_the_script() {
        let closed = Heap::with_scripts(|heap| vec![heap.table(&[])]);
        assert_eq!(
            SCREEN.shape(&closed, &located(&closed)),
            ScreenScriptShape::Absent
        );
    }
}
