//! An in-memory v1 cursor for a single bounded cycle. The parent owns persistence.
use crate::{safety::random_id, wire::*};
use serde_json::json;
pub struct Feed {
    v: V,
    events: Vec<V>,
    stream: bool,
}
impl Feed {
    pub fn new(build: V, steps: u64, fixture: bool, stream: bool) -> R<Self> {
        let advisory = |role: &str| json!({"role":role,"provider":"rules","model":"signal-v1","seconds":60,"tokens":24000,"output":4096,"port":null,"endpoint":null});
        let v = json!({"schema":"kryzz.events/v1","cycle":format!("cycle-{}",random_id(10)?),"state":"starting","fixture":fixture,
   "routes":{"build":build,"critic":advisory("critic"),"reviewer":advisory("reviewer")},"attempts":0,"call_cap":if fixture{0}else{steps},"step_cap":steps,"run":null,"proposal":null,"cursor":0});
        Ok(Self {
            v,
            events: vec![],
            stream,
        })
    }
    pub fn at(&self, after: usize) -> V {
        let mut out = self.v.clone();
        out["events"] = V::Array(self.events.get(after..).unwrap_or_default().to_vec());
        out
    }
    pub fn stage(&mut self, name: &'static str) -> R<()> {
        self.v["state"] = name.into();
        self.emit("stage", json!({}))
    }
    pub fn emit(&mut self, kind: &'static str, mut row: V) -> R<()> {
        ensure(self.events.len() < 64, "event_cap")?;
        if kind == "request" && self.v["fixture"] == false {
            let n = self.v["attempts"].as_u64().unwrap_or_default() + 1;
            ensure(
                n <= self.v["call_cap"].as_u64().unwrap_or_default(),
                "call_cap",
            )?;
            self.v["attempts"] = n.into();
        }
        let seq = self.events.len() + 1;
        let mut now = time::OffsetDateTime::now_utc();
        now = now.replace_nanosecond(0).map_err(|_| "clock")?;
        row["seq"] = seq.into();
        row["kind"] = kind.into();
        row["at"] = now
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|_| "clock")?
            .replace('Z', "+00:00")
            .into();
        row["stage"] = self.v["state"].clone();
        row["agent"] = row["stage"].clone();
        row["parent_id"] = V::Null;
        self.events.push(row);
        self.v["cursor"] = seq.into();
        if self.stream {
            send(&self.at(seq - 1))?;
        }
        Ok(())
    }
    pub fn verdict(&mut self, checks: V, passed: bool, diff: &str) -> R<()> {
        self.v["run"] = format!("app-{}", random_id(10)?).into();
        self.emit(
            "verdict",
            json!({"checks":checks,"passed":passed,"diff_sha256":hash(diff)}),
        )
    }
}
