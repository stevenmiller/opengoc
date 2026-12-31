# Police, FBI and courts

Check three things after trouble. The hot spot overlay shows relative activity on a block. Witnesses can support a specific case. FBI suspicion can rise from the balance between legitimate and illegal earnings even without a hot spot.

## Police and witnesses

The weekly heat map scales the busiest block to 255. Other blocks get activity × 255 / maximum when there is activity. Individual police hostility drifts toward the force average using (3 × personal hostility + force hostility) / 4. The documented staffing targets are 400 police and 100 FBI personnel. The detective cap is separate.

For a civilian who sees a crime, hostility minus fear must exceed the witness margin. GOC and Rare use 64, Standard uses 16 and Common uses 0. GL9 enables this choice by default. A difference of exactly 16 fails on Standard. Stealth and witness removal can still affect the case. GO5 lets intimidation deter a witness. GP10 avoids counting shopkeeper killing twice.


> Source: week, police_week::police_hostility_drift, city_rules::Witnesses, crime_commit and fix_registry.

## When the FBI notices your income

A good accountant helps even without tax evasion. Weekly gang processing first removes a tenth of positive suspicion, dropping the fraction of the amount removed. The FBI then considers the income ratio. Negative illegal income skips both the increase and this prosecution test.

<details><summary>Details and formulas</summary><p>Start with legal income × 10 / 10. For human gangs replace 10 in the numerator with 16 on Passive or 8 on Aggressive. For rivals use 14 on Aggressive. Raise this base to at least 100. Divide illegal income by the base and discard the fraction. Let K be two thirds of your accountant's Intelligence, or full Intelligence for a rival, with minimum 1 including no accountant. Increase = 2 × (whole ratio − 0.12 × K − 9.88), truncated toward zero and limited to 0–255. Total suspicion caps at 255.</p></details>

On Normal with no accountant and $500 legal income, $5,499 illegal gives a ratio of 10 and no increase. At $5,500 the ratio reaches 11 and adds 2. Above 200 total suspicion the FBI can select extortion if its current prosecution weight is below the extortion weight (20 in the documented rules).


> Source: gang_week::decay_suspicion and police::fbi_suspicion_increase.

## Custody and case timing

GL10 starts on. An arrest on an open police case sends the accused toward trial and makes free partners wanted. Optional GL12 keeps the trial trigger without adding those wanted flags. GL11 lets your lawyer approach the detectives on your cases.

The court advances existing cases before opening new police and then FBI cases. A new case starts with 4 waiting weeks. The next review can send it to trial early if everyone is arrested. An informer branch can add a 4-week stage before trial. Trial itself counts down 4 weeks. A dropped event or absence of living detainees can close the case. A separate player bail price or release schedule is **not yet verified**.


> Source: court_week::court_cases_week, trial case progression and fix_registry.

## Verdict and sentence

With a jury, average its hostility toward the accused gang, rounding up. The court uses the first accused to identify that gang. A missing jury can produce no verdict. With GL1 on, no verdict releases the accused. GOC can jail them on this path.

<details><summary>Details and formulas</summary><p>In the standard calculation, prosecution = deciding official's hostility + strictness + 2 × (crime weight + rounded jury hostility). Defence = lawyer skill / 2 + random integer from 255 through 320. Without a lawyer draw a substitute skill from 80 through 119. The documented multipliers are both 1. Equal totals acquit.</p></details>

Conviction removes the member from active service. GL3 fixes jail transfer for lieutenants and working hoods. GL2 processes every accused at closure where GOC could skip alternating entries. A convicted boss risks [immediate defeat](endings.md). The closed case has its own cleanup counter. A separate sentence in weeks by crime is **not yet verified**.


> Source: trial::verdict, court_week and fix_registry.
