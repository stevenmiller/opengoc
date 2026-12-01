// SPDX-License-Identifier: GPL-3.0-or-later
// [lane newgame] A new game started the way `App_start_game` 0x72BA90 starts it, then written by the original's own
// `Game_save` 0x65D320, as the field-by-field reference for the port's scenario start and new-city generation
// (crates/sim/examples/newgame_fields.rs, docs/newgame-compare.md).
//
//   mode scen: `Game_load` 0x450F80 on an UNPACKED scenario container (mode 4, single player), then optionally
//              `Launch_apply_leaders` 0x669190 with the launch block's player record 0;
//   mode city: `Game_new_city` 0x654C50("Data\economics.txt") (mode 2) with the launch block set up by the options
//              below. `StreetNames_assign` 0x654AD0("Data\street.ver", "Data\street.hor") runs after it, as
//              `App_start_game` runs it, unless "nostreets".
// Start-up as EmuWeekSave / EmuScenSave: C++ static constructors, `Game_ctor` 0x650EE0, `Constants_load` 0x72AED0,
// 0x5C1D80, the look records 0x727660(game + 0x7B8), sprites 0x5C2780, heads (each switchable, see the options).
// The C runtime `rand` (0x76B160, whose per-thread state the emulation has not) runs in Java from a state of 1, as the
// port's `CrtRng::default()`; "showcrt" logs every draw.
//
//   tools\ghidra.ps1 -Proj N EmuNewGameSave.java <game dir> <scen|city> <unpacked scenario .bin | seed hex> <out .bin> [options]
//
// Options (all optional):
//   R<hex>         player record 0 of the launch block 0x902944 (0x54 bytes as hex; applied in mode scen and used by
//                  `Gang_init` in mode city). Without it record 0 is empty (nothing applied).
//   P<hex,...>     the 10 launch setup dwords 0x902914 (game +0x25A8), comma separated (default all 0)
//   A<hex>         the four `GangIsAi` bytes (players [0x7C0014] + 0x5FC; the object is allocated when it is 0)
//   G<off>:<v>:<n> write <n> bytes of <v> at game + <off> after the constructor (e.g. the gang colours +0x214)
//   limit=<s>      wall-clock limit for one call (seconds, overflow to a stop)
//   drawlog        every game `rand()` call with its draw index
//   drawret        every game `rand()` call with its return address and containing function (up to drawmax<N>, 1600)
//   nocinit / noconst / nosprite / noheads / noapply / nostreets / quiet
//   fast / fastcheck / jit / nojit / pc53: passed to Emu as usual
// Prints: the constructor and start-up returns, the launch hook lines, the loaded / generated seed and draw count,
// the fast-hook check counters, and the size of every written chunk. Out file: unpacked container, chunks in the
// saved-game file order 25 .. 19, 16 .. 0, 18 (as `Game_save` writes them).
// @category OpenGOC
import java.io.ByteArrayOutputStream;
import java.nio.*;
import java.nio.file.*;
import java.util.*;

import ghidra.app.script.GhidraScript;

public class EmuNewGameSave extends GhidraScript {
	static final long GAME_RAND = 0x712500, GAME_SRAND = 0x7124f0, CRT_RAND = 0x76b160, SEED = 0x9008e4;
	static final long LOAD = 0x5f0f80, SELECT = 0x5f1020, READ = 0x5f11c0, WRITE = 0x5f1220, CREATE = 0x5f1050, SAVEFILE = 0x5f1000;
	static final long LAUNCH = 0x902910; // the launch block: +0x04 the 10 set-up dwords, +0x34 + 0x54 g player records
	Emu e;
	long game;
	long[] hold = { 1 };    // C runtime rand() state (srand(1): 1)
	int[] draws = { 0 };    // game rand() calls
	boolean showcrt;
	boolean drawlog;
	boolean ordlog;
	/** `drawret`: every game `rand()` call up to `drawretMax` with the caller's return address and function. */
	boolean drawret;
	long drawretMax = 1600;
	final List<Long> probes = new ArrayList<>();
	final java.util.Map<Long, Integer> probeHits = new java.util.HashMap<>();
	final int[] orders = { 0 };
	/** The return addresses on the stack that look like calls (the emulator's caller chain, as EmuScenStart's). */
	String chain(int max) {
		long esp = e.reg("ESP");
		StringBuilder sb = new StringBuilder();
		int n = 0;
		for (int i = 0; i < 160 && n < max; i++) {
			long v = e.u32(esp + 4 * i);
			if (v >= 0x401000 && v < 0x77e000) {
				ghidra.program.model.listing.Function f = getFunctionContaining(toAddr(v));
				if (f != null && getInstructionBefore(toAddr(v)) != null
					&& getInstructionBefore(toAddr(v)).getMnemonicString().startsWith("CALL")) {
					sb.append(" ").append(Long.toHexString(v));
					n++;
				}
			}
		}
		return sb.toString();
	}

	/** The next C runtime rand() value, as the exe's 0x76B160 computes it from the per-thread state. */
	long crtRand() {
		hold[0] = (hold[0] * 214013L + 2531011L) & 0xFFFFFFFFL;
		return (hold[0] >> 16) & 0x7FFF;
	}

	void setDeadline(List<String> rest) {
		for (int i = 0; i + 1 < rest.size(); i++) {
			if (rest.get(i).equals("limit")) {
				e.deadline = System.nanoTime() + Long.parseLong(rest.get(i + 1)) * 1_000_000_000L;
				println("wall-clock limit " + rest.get(i + 1) + " s");
			}
		}
	}

	/** The hook shared by every run: C runtime rand in Java, game rand counted, plus the container calls (load / save). */
	interface Extra {
		boolean at(long pc) throws Exception;
	}

	boolean run(Extra extra, Map<Integer, byte[]> chunks, Map<Integer, Integer> pos, int[] current, boolean reading,
		Map<Integer, ByteArrayOutputStream> written, boolean[] saved) throws Exception {
		return e.run(pc -> {
			long esp = e.reg("ESP");
			if (pc == GAME_SRAND) {
				long nextSeed = e.reg("ECX");
				println("game srand seed point: prior draws=" + draws[0] + " old=" + Long.toHexString(e.u32(SEED))
					+ " new=" + Long.toHexString(nextSeed) + chain(8));
				draws[0] = 0;
				e.emu.step(getMonitor());
			} else if (pc == CRT_RAND) {
				long v = crtRand();
				if (showcrt) {
					println("crt draw " + Long.toHexString(e.u32(esp)) + " -> " + v + " state " + Long.toHexString(hold[0]));
				}
				e.ret(0, v);
			} else if (probes.contains(pc)) {
				long ret = e.u32(esp);
				probeHits.merge(pc, 1, Integer::sum);
				println("call " + Long.toHexString(pc) + " ret=" + Long.toHexString(ret) + " #" + probeHits.get(pc) + " draw " + draws[0]
					+ " seed=" + Long.toHexString(e.u32(SEED)) + " ecx=" + Long.toHexString(e.reg("ECX")) + " id=" + Long.toHexString(e.u32(e.reg("ECX") + 0x40))
					+ " a1=" + e.u32(esp + 4) + " a2=" + e.u32(esp + 8) + " a3=" + e.u32(esp + 12) + chain(5));
				e.emu.step(getMonitor());
			} else if (ordlog && pc == 0x568670) {
				println("order " + (orders[0]++) + " serial=" + (int) e.u32(0x79d59c) + " ret=" + Long.toHexString(e.u32(esp)) + " draw " + draws[0] + chain(5));
				e.emu.step(getMonitor());
			} else if (pc == GAME_RAND) {
				if (drawlog) {
					println("d " + draws[0] + " seed=" + Long.toHexString(e.u32(SEED)) + chain(8));
				}
				if (drawret && draws[0] < drawretMax) {
					long ret = e.u32(esp);
					ghidra.program.model.listing.Function f = getFunctionContaining(toAddr(ret));
					println("dr " + draws[0] + " ret=" + Long.toHexString(ret) + " fn=" + (f == null ? "?" : f.getName())
						+ " ecx=" + Long.toHexString(e.reg("ECX")));
				}
				draws[0]++;
				e.emu.step(getMonitor());
			} else if (pc == LOAD && (chunks != null || written != null)) {
				e.ret(8, 1);
			} else if (pc == SELECT && (reading ? chunks != null : written != null)) {
				int id = (int) (e.u32(esp + 4) & 0xFF);
				if (reading) {
					boolean found = chunks.containsKey(id);
					if (found) {
						current[0] = id;
					}
					println("load: chunk " + id + (found ? "" : " (missing)"));
					e.ret(4, found ? 1 : 0);
				} else {
					current[0] = id;
					written.computeIfAbsent(id, k -> new ByteArrayOutputStream());
					e.ret(4, 1);
				}
			} else if (pc == CREATE && written != null) {
				int id = (int) (e.u32(esp + 4) & 0xFF);
				current[0] = id;
				written.computeIfAbsent(id, k -> new ByteArrayOutputStream());
				e.ret(4, 1);
			} else if (pc == READ && chunks != null) {
				long dst = e.u32(esp + 4), size = e.u32(esp + 8);
				byte[] c = chunks.get(current[0]);
				int at = current[0] < 0 ? 0 : pos.get(current[0]);
				if (reading && (c == null || at + size > c.length)) {
					// the container's own rule (EmuLoadV2, run 82 o): the read fails (returns 0) and copies nothing,
					// so the destination keeps what it had
					println("read past the end of chunk " + current[0] + " at " + at + " (+" + size + ") from " + Long.toHexString(e.u32(esp)) + ": returns 0, no copy");
					e.ret(8, 0);
					return true;
				}
				e.write(dst, Arrays.copyOfRange(c, at, (int) (at + size)));
				pos.put(current[0], (int) (at + size));
				e.ret(8, 1);
			} else if (pc == READ && !reading && written != null) {
				println("Game_save reads chunk " + current[0] + " at " + Long.toHexString(e.u32(esp)));
				return false;
			} else if (pc == WRITE && written != null) {
				long src = e.u32(esp + 4), size = e.u32(esp + 8);
				written.computeIfAbsent(current[0], k -> new ByteArrayOutputStream()).write(e.read(src, (int) size), 0, (int) size);
				e.ret(8, 1);
			} else if (pc == SAVEFILE && saved != null) {
				saved[0] = true;
				return false;
			} else if (extra != null) {
				return extra.at(pc);
			} else {
				return false;
			}
			return true;
		});
	}

	@Override
	protected void run() throws Exception {
		List<String> a = new ArrayList<>(Arrays.asList(getScriptArgs()));
		e = new Emu(this, Paths.get(a.get(0)));
		String mode = a.get(1), input = a.get(2);
		Path out = Paths.get(a.get(3));
		// start-up stubs, as EmuWeekSave: graphics 0x6A0570 / 0x6A08F0, trig tables 0x6AF560, the DirectDraw parts of
		// the look-record loader 0x727660, the UI message pump 0x72E160, two surface routines of the organiser
		List<String> hooks = new ArrayList<>(List.of("6a0570:8:ecx", "6a08f0:0:0", "6af560:0:0", "727db0:0:1", "72e160:0:1", "5ce720:16:0", "5cee30:8:0",
			"5d0850:4:0")); // 5d0850: a text drawing call (SetBkMode / TextOutA) on a surface the emulation has no object for; Economy_new reaches it on some launch blocks
		hooks.addAll(a.subList(4, a.size()));
		List<String> rest = e.parseHooks(hooks);
		setDeadline(rest);
		showcrt = rest.contains("showcrt");
		drawlog = rest.contains("drawlog");
		ordlog = rest.contains("ordlog");
		drawret = rest.contains("drawret");
		for (String x : rest) {
			if (x.matches("drawmax[0-9]+")) {
				drawretMax = Long.parseLong(x.substring("drawmax".length()));
			}
		}
		for (String x : rest) {
			if (x.matches("C[0-9a-fA-F]+")) {
				probes.add(Long.parseLong(x.substring(1), 16));
				e.bp(Long.parseLong(x.substring(1), 16));
			}
		}
		if (ordlog) {
			e.bp(0x568670);
		}
		byte[] rec = null;
		long[] setup = new long[10];
		byte[] ai = null;
		long loader = 0x450f80; // Game_load (scenario layout); 0x657D90 loads a saved-game file (a tutorial)
		List<long[]> gwrites = new ArrayList<>();
		for (String x : rest) {
			if (x.startsWith("R")) {
				rec = hex(x.substring(1));
				println("player record 0: " + rec.length + " bytes");
			} else if (x.startsWith("P")) {
				String[] d = x.substring(1).split("[.,]"); // the headless splits its script arguments on commas
				for (int i = 0; i < d.length && i < 10; i++) {
					setup[i] = Long.parseLong(d[i].startsWith("0x") ? d[i].substring(2) : d[i], 16);
				}
				println("setup dwords: " + Arrays.toString(setup));
			} else if (x.startsWith("L") && x.length() > 1) {
				loader = Long.parseLong(x.substring(1), 16);
				println("loader: " + Long.toHexString(loader));
			} else if (x.startsWith("A")) {
				ai = hex(x.substring(1));
				println("GangIsAi bytes: " + ai.length);
			} else if (x.startsWith("G") && x.length() > 1) {
				String[] p = x.substring(1).split(":");
				gwrites.add(new long[] { Long.parseLong(p[0], 16), Long.parseLong(p[1], 16), Long.parseLong(p[2]) });
			}
		}

		// --- the scenario file (mode scen) ---
		Map<Integer, byte[]> chunks = null;
		Map<Integer, Integer> pos = new HashMap<>();
		if (mode.equals("scen")) {
			byte[] data = Files.readAllBytes(Paths.get(input));
			chunks = new HashMap<>();
			ByteBuffer bb = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
			int count = bb.getInt(0), p = 4;
			for (int i = 0; i < count; i++) {
				int id = data[p] & 0xFF, size = bb.getInt(p + 5);
				chunks.put(id, Arrays.copyOfRange(data, p + 9, p + 9 + size));
				pos.put(id, 0);
				p += 9 + size;
			}
			println("scenario container: " + count + " chunks, " + data.length + " bytes");
			for (long h : new long[] { LOAD, SELECT, READ }) {
				e.bp(h);
			}
		} else if (!mode.equals("city")) {
			throw new IllegalArgumentException("mode must be scen or city: " + mode);
		}

		// --- construct and start up (EmuWeekSave's order) ---
		if (!rest.contains("nocinit")) {
			e.cinit();
		}
		// the two random generators run in the hook (the C runtime one needs TlsGetValue, which the emulation has not)
		e.bp(GAME_RAND);
		e.bp(CRT_RAND);
		game = e.alloc(0x40000, 0x657d90);
		long name = e.allocString(mode.equals("city") ? "Data\\economics.txt" : "scene.bin");
		e.w32(0x7c0024, game);
		e.call(0x650ee0, game, 0);
		println("constructor: " + e.run(pc -> stubs(pc)));
		List<long[]> startup = new ArrayList<>();
		if (!rest.contains("noconst")) {
			startup.add(new long[] { 0x72aed0, 0 });
		}
		startup.add(new long[] { 0x5c1d80, 0 });
		startup.add(new long[] { 0x727660, 0x7b8 });
		for (long[] f : startup) {
			long crtBefore = hold[0];
			e.call(f[0], game + f[1]);
			println("start-up call " + Long.toHexString(f[0]) + ": " + e.run(pc -> stubs(pc)) + " EAX=" + Long.toHexString(e.reg("EAX")) + " crt " + crtBefore + "->" + hold[0]);
		}
		if (!rest.contains("nosprite")) {
			println("sprites: " + e.loadSprites(game));
		}
		if (!rest.contains("noheads")) {
			println("heads: " + e.loadHeads());
		}
		// the launch block's set-up dwords and player record (mode city reads them in Gang_init; mode scen only the
		// record, through Launch_apply_leaders)
		for (int i = 0; i < 10; i++) {
			e.w32(LAUNCH + 4 + 4 * i, setup[i]);
		}
		byte[] zero = new byte[0x54];
		for (int g = 0; g < 4; g++) {
			e.write(LAUNCH + 0x34 + 0x54 * g, zero);
		}
		if (rec != null) {
			e.write(LAUNCH + 0x34, rec);
			println("record 0 written at " + Long.toHexString(LAUNCH + 0x34));
		}
		if (ai != null && ai.length >= 4) {
			long players = e.u32(0x7c0014);
			if (players == 0) {
				players = e.alloc(0x1000, 0x46b7c0);
				e.w32(0x7c0014, players);
			}
			e.write(players + 0x5fc, ai);
			println("GangIsAi bytes at " + Long.toHexString(players + 0x5fc));
		}
		for (long[] w : gwrites) {
			e.write(game + w[0], le(w[1], (int) w[2]));
			println("game +" + Long.toHexString(w[0]) + " = " + Long.toHexString(w[1]) + " (" + w[2] + " bytes)");
		}
		if (rest.contains("trig")) { // as EmuWeekSave: Trig_tables_init 0x6AF560 is stubbed
			writeTrigTables();
			println("trig tables written");
		}
		println("crt state before the generator / loader: " + hold[0]);

		// --- the start itself ---
		boolean ok;
		if (mode.equals("scen")) {
			int[] current = { -1 };
			e.bp(GAME_SRAND); // identify and reset the counted stream at Game_load's stored-seed srand
			e.call(loader, game, name);
			ok = run(null, chunks, pos, current, true, null, null);
			println("loader returned: " + ok + " EAX=" + Long.toHexString(e.reg("EAX")) + " seed=" + (int) e.u32(SEED) + " draws=" + draws[0]
				+ " crt=" + hold[0]);
			if (rest.contains("ids")) {
				ids("after-load");
			}
			for (Map.Entry<Integer, byte[]> c : new TreeMap<>(chunks).entrySet()) {
				if (pos.get(c.getKey()) != c.getValue().length) {
					println("chunk " + c.getKey() + ": read " + pos.get(c.getKey()) + " of " + c.getValue().length);
				}
			}
			if (!ok) {
				e.emu.dispose();
				return;
			}
			if (loader == 0x657d90 && rec != null) {
				// launch mode 6 (`App_start_game` 0x72BA90) keeps the player record across the saved-game load, which
				// itself rewrites the launch block's records from the four gangs (`Game_load_saved` 0x657D90 ->
				// 0x65D200): write the record back before `Launch_apply_leaders`, as the game does
				e.write(LAUNCH + 0x34, rec);
				println("record 0 restored after the saved-game load");
			}
			if (rec != null && !rest.contains("noapply")) {
				int before = draws[0];
				long crtBefore = hold[0];
				e.call(0x669190, game, LAUNCH);
				ok = run(null, null, null, null, false, null, null);
				println("Launch_apply_leaders: " + ok + " draws +" + (draws[0] - before) + " crt " + crtBefore + "->" + hold[0]);
				if (rest.contains("ids")) {
					ids("after-leaders");
				}
			}
		} else {
			long seed = Long.parseLong(input.startsWith("0x") ? input.substring(2) : input, 16);
			e.w32(SEED, seed);
			println("game seed before Game_new_city: " + Long.toHexString(seed));
			e.call(0x654c50, game, name);
			ok = run(null, null, null, null, false, null, null);
			println("Game_new_city returned: " + ok + " EAX=" + Long.toHexString(e.reg("EAX")) + " seed=" + (int) e.u32(SEED) + " (0x" + Long.toHexString(e.u32(SEED))
				+ ") draws=" + draws[0]);
			if (!ok) {
				e.emu.dispose();
				return;
			}
			if (!rest.contains("nostreets")) {
				long ver = e.allocString("Data\\street.ver"), hor = e.allocString("Data\\street.hor");
				int before = draws[0];
				long crtBefore = hold[0];
				e.call(0x654ad0, game, ver, hor);
				ok = run(null, null, null, null, false, null, null);
				println("StreetNames_assign returned: " + ok + " draws +" + (draws[0] - before) + " crt " + crtBefore + "->" + hold[0]);
			}
		}

		if (rest.contains("clock")) {
			// run the clock reset (0x5C3C50) which `App_start_game` calls after the start: `week_start = time =
			// GetTickCount()` (the emulator's stub returns 1000). The two fields are a real-time snapshot, so they
			// cannot equal a port save's; the option is for showing that.
			e.call(0x5c3c50, game);
			println("Game_reset_clock 0x5C3C50: " + e.run(null) + " g_16dc=" + e.u32(game + 0x16dc) + " g_944=" + e.u32(game + 0x944));
		}
		if (rest.contains("news")) {
			// `App_start_game` opens the organiser after the start, whose first call is `News_build` -> 0x43B130
			// (every report tip ages by one, one past 7 is freed). The report object is global 0x7C0038.
			long rep = e.u32(0x7c0038);
			if (rep != 0) {
				e.call(0x43b130, rep);
				println("News_build tip ageing 0x43B130: " + e.run(null));
			} else {
				println("News_build tip ageing: no report object at 0x7C0038");
			}
		}
		if (rest.contains("ids")) {
			ids("before-save");
		}
		// --- the original's Game_save 0x65D320 with the container writes captured (EmuWeekSave's "gamesave") ---
		for (long h : new long[] { LOAD, SELECT, READ, WRITE, CREATE, SAVEFILE }) {
			e.bp(h);
		}
		Map<Integer, ByteArrayOutputStream> written = new TreeMap<>();
		int[] cur = { -1 };
		boolean[] saved = { false };
		long sname = e.allocString("saved.bin");
		e.call(0x65d320, game, sname);
		boolean gok = run(null, null, null, cur, false, written, saved);
		int[] order = { 25, 24, 23, 22, 21, 20, 19, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 18 };
		ByteArrayOutputStream f = new ByteArrayOutputStream();
		f.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(0, written.size()).array());
		for (int id : order) {
			ByteArrayOutputStream c = written.get(id);
			if (c == null) {
				continue;
			}
			byte[] d = c.toByteArray();
			ByteBuffer hd = ByteBuffer.allocate(9).order(ByteOrder.LITTLE_ENDIAN);
			hd.put(0, (byte) id).putInt(1, 0).putInt(5, d.length);
			f.write(hd.array());
			f.write(d);
			println("chunk " + id + ": wrote " + d.length + " bytes");
		}
		Files.write(out, f.toByteArray());
		println("Game_save reached=" + saved[0] + " run=" + gok + " chunks=" + written.keySet() + " seed=" + Long.toHexString(e.u32(SEED))
			+ " draws=" + draws[0] + " crt=" + hold[0]);
		if (rest.contains("ids")) {
			ids("after-save");
		}
		if (e.fast) {
			println("fast hooks: hits=" + e.fastHits + " iterations=" + e.fastIters + " checked=" + e.fastChecked + " mismatch=" + e.fastMismatch);
		}
		e.emu.dispose();
	}

	/** "ids": the object id counter `game + 0x16F4` and the global object list `game + 0x24` (nodes: next at +4). */
	void ids(String label) {
		long n = 0, head = e.u32(game + 0x24);
		StringBuilder first = new StringBuilder();
		for (long node = head; node != 0 && n < 100000; node = e.u32(node + 4), n++) {
			long o = e.u32(node);
			if (n < 3) {
				first.append(" ").append(Long.toHexString(o)).append(":id=").append(e.u32(o + 0x40)).append(",t=").append(e.u32(o + 0xa) & 0xff);
			}
		}
		println("ids " + label + " g16f4=" + e.u32(game + 0x16f4) + " list24=" + n + first);
	}

	/** As EmuSteps / EmuWeekSave: `Trig_tables_init` 0x6AF560 is stubbed, so the tables are computed here. */
	void writeTrigTables() throws Exception {
		final double PI = 3.1415926536;
		ByteBuffer rows = ByteBuffer.allocate(8 * 321 * 4).order(ByteOrder.LITTLE_ENDIAN);
		int n = 2;
		for (int r = 0; r < 8; r++) {
			int count = (n >> 2) + n;
			double half = n >> 1;
			for (int i = 0; i < count; i++) {
				rows.putInt((r * 321 + i) * 4, roundAway(Math.sin(i * PI / half) * 65536.0));
			}
			rows.putInt((r * 321 + 320) * 4, roundAway(Math.tan(PI / n) * 131072.0));
			n *= 2;
		}
		e.write(0x8fce80, rows.array());
		ByteBuffer cos = ByteBuffer.allocate(33 * 4).order(ByteOrder.LITTLE_ENDIAN);
		ByteBuffer tan = ByteBuffer.allocate(33 * 4).order(ByteOrder.LITTLE_ENDIAN);
		for (int j = 0; j < 33; j++) {
			double a = j * PI * 0.0078125;
			cos.putInt(j * 4, (int) (Math.cos(a) * 65536.0));
			tan.putInt(j * 4, (int) (Math.tan(a) * 65536.0));
		}
		e.write(0x8fcdf8, cos.array());
		e.write(0x8fce7c, le(0x8ff19c, 4));
		e.write(0x8fcd70, tan.array());
	}

	static int roundAway(double x) {
		return (int) (x < 0 ? x - 0.5 : x + 0.5);
	}

	/** The start-up calls' own hook: C runtime rand only (game rand counted too, it draws none). */
	boolean stubs(long pc) throws Exception {
		if (pc == CRT_RAND) {
			e.ret(0, crtRand());
			return true;
		} else if (pc == GAME_RAND) {
			draws[0]++;
			return true;
		}
		return false;
	}

	static byte[] hex(String s) {
		byte[] b = new byte[s.length() / 2];
		for (int i = 0; i < b.length; i++) {
			b[i] = (byte) Integer.parseInt(s.substring(2 * i, 2 * i + 2), 16);
		}
		return b;
	}

	static byte[] le(long val, int size) {
		byte[] b = new byte[size];
		for (int k = 0; k < size; k++) {
			b[k] = (byte) (val >> (8 * k));
		}
		return b;
	}
}
