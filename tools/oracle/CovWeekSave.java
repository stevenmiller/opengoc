// SPDX-License-Identifier: GPL-3.0-or-later
// Routine manifest (tools/manifest_*.py, docs/routine-manifest.md): EmuWeekSave.java (the weekly oracle: Week_end, and
// for "proc" the week processing and the gangs' turns, then the original's Game_save) plus a call count of every function
// of the program, as CovMarker.java does for the tick specs. Counting starts when the loader line is printed (the
// loaded game, before the first spec command) and the counts are copied at every "pre #9008e4" line (the spec's
// readpre after each step); the LAST copy is written, so the oracle's own Game_save (the gamesave command, after the last
// readpre) is not in the numbers. Output file: the environment variable COV_OUT, one line per function with at
// least one call: "<entry hex>\t<calls>\t<function name in the project>", most calls first. Needs the JIT core (default).
//   COV_OUT=<file> analyzeHeadless ... -postScript CovWeekSave.java <EmuWeekSave arguments>
// @category OpenGOC
import java.io.PrintWriter;
import java.util.*;

import ghidra.program.model.listing.Function;

public class CovWeekSave extends EmuWeekSave {
	boolean counting;
	final List<Function> funcs = new ArrayList<>();
	final Map<Long, Long> snap = new LinkedHashMap<>();
	final Map<Long, String> names = new HashMap<>();
	int steps;

	@Override
	public void println(String s) {
		super.println(s);
		if (s == null || e == null || !(e.emu instanceof EmuJit)) {
			return;
		}
		EmuJit j = (EmuJit) e.emu;
		if (!counting && s.startsWith("loader:")) {
			counting = true;
			for (Function f : getCurrentProgram().getFunctionManager().getFunctions(true)) {
				if (f.isExternal() || f.isThunk()) {
					continue;
				}
				funcs.add(f);
				names.put(f.getEntryPoint().getOffset(), f.getName());
				j.countHits(f.getEntryPoint().getOffset());
			}
			super.println("cov: counting " + funcs.size() + " function entries");
		} else if (counting && s.startsWith("pre #9008e4")) {
			snap.clear();
			for (Function f : funcs) {
				long a = f.getEntryPoint().getOffset();
				long n = j.hits(a);
				if (n > 0) {
					snap.put(a, n);
				}
			}
			steps++;
			super.println("cov: snapshot " + steps + ": " + snap.size() + " functions called");
		}
	}

	@Override
	protected void run() throws Exception {
		super.run();
		if (!counting) {
			super.println("cov: no loader line, nothing counted");
			return;
		}
		List<Map.Entry<Long, Long>> rows = new ArrayList<>(snap.entrySet());
		rows.sort((x, y) -> Long.compare(y.getValue(), x.getValue()));
		String out = System.getenv("COV_OUT");
		if (out == null) {
			out = "cov.tsv";
		}
		try (PrintWriter w = new PrintWriter(out)) {
			for (Map.Entry<Long, Long> r : rows) {
				w.println(Long.toHexString(r.getKey()) + "\t" + r.getValue() + "\t" + names.get(r.getKey()));
			}
		}
		super.println("cov: " + rows.size() + " functions called, written to " + out);
	}
}
