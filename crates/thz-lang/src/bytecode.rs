//! IR compilation and disassembly listing (`thz ir` / `thz disasm`).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::Program;

#[derive(Clone, Debug)]
pub struct CompiledProgram {
    pub program: Program,
}

pub fn compile_program(prog: &Program) -> CompiledProgram {
    CompiledProgram {
        program: prog.clone(),
    }
}

impl CompiledProgram {
    pub fn disasm_listing(&self) -> String {
        let mut out = format!("; THZ-LANG IR Listing: {}\n", self.program.name);
        out.push_str(&format!(
            "; Structs: {} | Enums: {} | Rules: {} | Ops: {} | TopStmts: {}\n\n",
            self.program.structs.len(),
            self.program.enums.len(),
            self.program.rules.len(),
            self.program.operations.len(),
            self.program.top_stmts.len()
        ));
        for s in &self.program.structs {
            out.push_str(&format!(
                ".struct {} (columnar={}, fields={}, invariants={})\n",
                s.name,
                s.columnar,
                s.fields.len(),
                s.invariants.len()
            ));
        }
        for e in &self.program.enums {
            out.push_str(&format!(".enum {} [{}]\n", e.name, e.variants.join(", ")));
        }
        for c in &self.program.cobol_blocks {
            out.push_str(&format!(".cobol_block ({} bytes)\n", c.len()));
        }
        for op in &self.program.operations {
            let ps: Vec<String> = op.params.iter().map(|(n, _)| n.clone()).collect();
            let qual = match &op.rule_name {
                Some(r) => format!("{}.{}", r, op.name),
                None => op.name.clone(),
            };
            out.push_str(&format!(
                "\n.op {}({}) [idemp={}, reqs={}, ens={}, stmts={}]\n",
                qual,
                ps.join(", "),
                op.idempotent,
                op.requires.len(),
                op.ensures.len(),
                op.body.len()
            ));
        }
        out
    }
}
