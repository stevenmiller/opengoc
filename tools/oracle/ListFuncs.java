// SPDX-License-Identifier: GPL-3.0-or-later
// Writes every function of the program to the file named by the environment variable FUNCS_OUT: "<entry hex>	<size in addresses>	<fn|thunk|ext>	<name>" (tools/manifest_classify.py input; private).
// @category OpenGOC
import java.io.PrintWriter;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;

public class ListFuncs extends GhidraScript {
	@Override
	protected void run() throws Exception {
		try (PrintWriter w = new PrintWriter(System.getenv("FUNCS_OUT"))) {
			for (Function f : getCurrentProgram().getFunctionManager().getFunctions(true)) {
				w.println(Long.toHexString(f.getEntryPoint().getOffset()) + "\t" + f.getBody().getNumAddresses() + "\t" + (f.isThunk() ? "thunk" : f.isExternal() ? "ext" : "fn") + "\t" + f.getName());
			}
		}
	}
}
