use super::{Battle, Effects, MAX_SPARKS, Spark, vec3};

impl Effects {
    pub(super) fn show_treatment(&mut self, battle: &Battle, show_ring: bool, dt: f32) {
        if show_ring && let Some((i, range)) = battle.units.iter().enumerate().find_map(|(i,u)| {
            if u.army & 128 == 0 { return None; }
            let range = match u.specialist().or_else(|| battle.armor(i)) {
                Some(sim::Kind::Medic) => sim::MEDIC_RANGE,
                Some(sim::Kind::FieldMedic) => sim::FIELD_MEDIC_RANGE,
                Some(sim::Kind::Sergeant) => sim::SERGEANT_RANGE,
                _ => return None,
            };
            Some((i,range))
        }) {
            let [x, z] = battle.place(i);
            self.chosen = [x, z, (range / sim::ONE) as f32];
        }
        // Keep the pulse attached to both units as they move.
        self.healing.retain_mut(|(from, to, age)| {
            *age += dt;
            if *age >= 0.65 || battle.units[*to as usize].figure == sim::FALLEN {
                return false;
            }
            if self.sparks.len() + 3 <= MAX_SPARKS {
                let [x, z] = battle.place(*to as usize);
                let at = vec3(x, 6. + *age * 3., z);
                let color = vec3(0.2, 5., 1.8);
                let strength = 1. - *age / 0.65;
                let arm = vec3(0.84, 0., 0.);
                for axis in [1., -1.] {
                    self.sparks.push(Spark {
                        a: at - arm,
                        b: at + arm,
                        width: 0.27,
                        color,
                        strength,
                        spare: axis,
                    });
                }
                if *age < 0.26 && battle.units[*from as usize].figure != sim::FALLEN {
                    let [mx, mz] = battle.place(*from as usize);
                    self.sparks.push(Spark {
                        a: vec3(mx, 3.7, mz),
                        b: vec3(x, 3., z),
                        width: 0.13,
                        color,
                        strength: 0.55 * (1. - *age / 0.26),
                        spare: 0.,
                    });
                }
            }
            true
        });
    }
}

#[cfg(test)]
#[test]
fn pulse_follows_the_patient_then_fades() {
    let mut battle = Battle::new(0, &[], 0, crate::GAME, crate::battle::SEED, None);
    battle.units[0].figure = 14;
    battle.units[1].figure = 0;
    battle.units[1].army = 0;
    battle.choose(&[0], false);
    let [x, z] = battle.place(0);
    let mut fx = Effects::new(&[]);
    fx.take(sim::Event::Heal { from: 0, to: 1 }, &battle);
    fx.update(0.05);
    fx.stand(&battle, None, None);
    assert_eq!(fx.chosen, [x, z, (sim::MEDIC_RANGE / sim::ONE) as f32]);
    assert_eq!(fx.sparks.len(), 3);
    battle.units[1].from = [4., 5.];
    battle.units[1].to = [4., 5.];
    battle.choose(&[], false);
    fx.update(0.3);
    fx.stand(&battle, None, None);
    assert_eq!(fx.chosen, [0.; 3]);
    assert_eq!(fx.sparks.len(), 2);
    assert_eq!(fx.sparks[0].a.z, 5.);
    fx.update(0.4);
    fx.stand(&battle, None, None);
    assert!(fx.sparks.is_empty() && fx.healing.is_empty());
}

#[cfg(test)]
#[test]
fn specialist_support_ranges_match_the_simulation_while_firing() {
    use sim::{Kind, ONE};
    let mut battle = Battle::new(0, &[], 0, crate::GAME, crate::battle::SEED, None);
    let mut fx = Effects::new(&[]);
    battle.choose(&[0], false);
    for (kind, range) in [(Kind::Sergeant, sim::SERGEANT_RANGE), (Kind::FieldMedic, sim::FIELD_MEDIC_RANGE)] {
        let role = Kind::SPECIALISTS.iter().position(|&k| k == kind).unwrap();
        battle.units[0].figure = 0x80 | 7 << 4 | role as u8;
        fx.stand(&battle, None, None);
        assert_eq!(fx.chosen[2], (range / ONE) as f32);
    }
}
