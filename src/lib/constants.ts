// The physical constants the engine knows, for the constants picker. `insert` is what goes onto
// the Paper; the engine reads it as the constant (see CONSTANTS in engine/src/units.rs).

export interface PhysicalConstant {
  /** How it is shown: LaTeX. */
  symbol: string;
  /** What is typed onto the Paper. */
  insert: string;
  name: string;
  /** The value in SI, as LaTeX with its unit. */
  value: string;
  /** Exact by the 2019 SI definition; otherwise a CODATA 2022 measurement. */
  exact: boolean;
  /** Other words to find it by. */
  keywords: string;
}

export const PHYSICAL_CONSTANTS: PhysicalConstant[] = [
  { symbol: "c_{0}", insert: "c_{0}", name: "Speed of light", value: "299\,792\,458\ \mathrm{m/s}", exact: true, keywords: "light vacuum relativity" },
  { symbol: "g_{n}", insert: "g_{n}", name: "Standard gravity", value: "9.806\,65\ \mathrm{m/s^2}", exact: true, keywords: "gravity acceleration weight earth" },
  { symbol: "G_{N}", insert: "G_{N}", name: "Gravitational constant", value: "6.674\,30\times10^{-11}\ \mathrm{m^3/(kg\,s^2)}", exact: false, keywords: "newton gravitation orbit" },
  { symbol: "h_{P}", insert: "h_{P}", name: "Planck constant", value: "6.626\,070\,15\times10^{-34}\ \mathrm{J\,s}", exact: true, keywords: "quantum photon" },
  { symbol: "\hbar", insert: "\hbar", name: "Reduced Planck constant", value: "\frac{h_{P}}{2\pi}\approx1.054\,571\,8\times10^{-34}\ \mathrm{J\,s}", exact: true, keywords: "hbar dirac quantum" },
  { symbol: "q_{e}", insert: "q_{e}", name: "Elementary charge", value: "1.602\,176\,634\times10^{-19}\ \mathrm{C}", exact: true, keywords: "electron proton charge e" },
  { symbol: "m_{e}", insert: "m_{e}", name: "Electron mass", value: "9.109\,383\,7139\times10^{-31}\ \mathrm{kg}", exact: false, keywords: "electron" },
  { symbol: "m_{p}", insert: "m_{p}", name: "Proton mass", value: "1.672\,621\,925\,95\times10^{-27}\ \mathrm{kg}", exact: false, keywords: "proton nucleus" },
  { symbol: "\varepsilon_{0}", insert: "\varepsilon_{0}", name: "Vacuum permittivity", value: "8.854\,187\,8188\times10^{-12}\ \mathrm{F/m}", exact: false, keywords: "epsilon electric coulomb capacitor" },
  { symbol: "\mu_{0}", insert: "\mu_{0}", name: "Vacuum permeability", value: "1.256\,637\,061\,27\times10^{-6}\ \mathrm{N/A^2}", exact: false, keywords: "mu magnetic" },
  { symbol: "k_{B}", insert: "k_{B}", name: "Boltzmann constant", value: "1.380\,649\times10^{-23}\ \mathrm{J/K}", exact: true, keywords: "temperature thermal gas entropy" },
  { symbol: "N_{A}", insert: "N_{A}", name: "Avogadro constant", value: "6.022\,140\,76\times10^{23}\ \mathrm{mol^{-1}}", exact: true, keywords: "mole chemistry" },
];
