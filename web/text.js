// Everything the page says about heroes and upgrades. The numbers match sim/src/heroes.rs.
export const HEROES = {
  Ember: {
    role: "Shoots from far away",
    skill: ["Fireball", "Bursts on the first enemy it meets and hurts everyone close by."],
    ult: ["Meteor", "Lands on the nearest enemy after a second and leaves the ground burning."],
    color: "#ff9440",
  },
  Cairn: {
    role: "Fights up close, has the most health",
    skill: ["Charge", "Runs forward, shoves enemies along and stuns them."],
    ult: ["Quake", "Stuns every enemy around Cairn and gives Cairn a shield."],
    color: "#5ce6d8",
  },
  Fern: {
    role: "Heals and slows",
    skill: ["Seed", "Flies through everyone: heals your teammate, hurts and slows enemies."],
    ult: ["Bloom", "Five seconds of flowers that heal your team and slow enemies."],
    color: "#a6f070",
  },
  Gale: {
    role: "Fast, fights up close",
    skill: ["Dash", "Cuts through everyone in the way. Ready again at once after a takedown."],
    ult: ["Storm", "Spins for three seconds, faster than usual, and can't be stunned."],
    color: "#90dcff",
  },
};

export const UPGRADES = [
  ["Sharper", "Attack damage +15%"],
  ["Tougher", "Health +15%"],
  ["Quicker", "Attack speed +15%"],
  ["Lighter", "Walking speed +7%"],
  ["Focus", "Skill ready 14% sooner"],
  ["Stronger", "Skill and ultimate +18%"],
  ["Drain", "Attacks heal you for 12% of their damage"],
  ["Shepherd", "You push the tortoise 40% harder"],
  ["Fury", "Fighting charges your ultimate 25% faster"],
];

export const ICONS = {
  0: "M4 20 16 8l2-5 3 3-5 2L4 20Zm3-7 4 4",
  1: "M12 21s-8-5-8-11a4.5 4.5 0 0 1 8-3 4.5 4.5 0 0 1 8 3c0 6-8 11-8 11Z",
  2: "M13 2 5 14h6l-1 8 9-13h-6l0-7Z",
  3: "M3 8h11a3 3 0 1 0-3-3M3 12h16a3 3 0 1 1-3 3M3 16h8a3 3 0 1 1-3 3",
  4: "M12 3a9 9 0 1 0 9 9M12 7v5l3 2M17 3l4 4",
  5: "M12 2l2.5 7H22l-6 4.5 2.3 7.5L12 16.5 5.7 21 8 13.5 2 9h7.5Z",
  6: "M12 3s6 7 6 11a6 6 0 0 1-12 0c0-4 6-11 6-11Z",
  7: "M4 15a8 6 0 0 1 16 0ZM6 15v4M18 15v4M20 13l2-1M12 9V4M9 5h6",
  8: "M12 22c4 0 7-3 7-7 0-5-5-6-4-12-5 2-7 6-6 9-2-1-2-3-2-3-1 2-2 4-2 6 0 4 3 7 7 7Z",
};
