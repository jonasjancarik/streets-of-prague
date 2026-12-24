//! Tiny test-only evaluator for the actual parsed pure WGSL helper IR.
//! Unsupported statements/operators fail; this is not a shader/GPU simulator.
use wgpu::naga::{
    self, BinaryOperator as B, Expression as E, Literal as L, MathFunction as M, UnaryOperator as U,
};
#[derive(Clone, Debug)]
pub enum Value {
    Float(f32),
    Vector(Vec<f32>),
    Matrix(Vec<Vec<f32>>),
    Bool(bool),
}
impl Value {
    pub fn float(x: f64) -> Self {
        Self::Float(x as f32)
    }
    pub fn vector(x: &[f64]) -> Self {
        Self::Vector(x.iter().map(|&x| x as f32).collect())
    }
    pub fn components(&self) -> Vec<f32> {
        match self {
            Self::Float(x) => vec![*x],
            Self::Vector(v) => v.clone(),
            _ => panic!("numeric value expected {self:?}"),
        }
    }
    fn map(&self, f: impl Fn(f32) -> f32) -> Self {
        match self {
            Self::Float(x) => Self::Float(f(*x)),
            Self::Vector(v) => Self::Vector(v.iter().copied().map(f).collect()),
            _ => panic!("scalar/vector expected"),
        }
    }
    fn zip(&self, b: &Self, f: impl Fn(f32, f32) -> f32) -> Self {
        let a = self.components();
        let b = b.components();
        let v: Vec<_> = (0..a.len().max(b.len()))
            .map(|i| f(a[i % a.len()], b[i % b.len()]))
            .collect();
        if v.len() == 1 {
            Self::Float(v[0])
        } else {
            Self::Vector(v)
        }
    }
    fn scalar(&self) -> f32 {
        match self {
            Self::Float(v) => *v,
            _ => panic!("float expected"),
        }
    }
}
pub fn run(module: &naga::Module, name: &str, args: &[Value]) -> Value {
    let (_, function) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some(name))
        .unwrap();
    execute(module, function, args)
}
fn execute(module: &naga::Module, function: &naga::Function, args: &[Value]) -> Value {
    let mut eval = Eval {
        module,
        function,
        args,
        cache: vec![None; function.expressions.len()],
    };
    for statement in function.body.iter() {
        match statement {
            naga::Statement::Emit(_) => {}
            naga::Statement::Call {
                function,
                arguments,
                result: Some(result),
            } => {
                let args: Vec<_> = arguments.iter().map(|h| eval.value(*h)).collect();
                let value = execute(module, &module.functions[*function], &args);
                eval.cache[result.index()] = Some(value);
            }
            naga::Statement::Return { value: Some(v) } => return eval.value(*v),
            other => panic!("unsupported pure shader statement {other:?}"),
        }
    }
    panic!("pure function did not return")
}
struct Eval<'a> {
    module: &'a naga::Module,
    function: &'a naga::Function,
    args: &'a [Value],
    cache: Vec<Option<Value>>,
}
impl Eval<'_> {
    fn value(&mut self, h: naga::Handle<E>) -> Value {
        if let Some(v) = &self.cache[h.index()] {
            return v.clone();
        }
        let v = match self.function.expressions[h].clone() {
            E::Literal(v) => literal(v),
            E::FunctionArgument(i) => self.args[i as usize].clone(),
            E::Constant(c) => match self.module.global_expressions[self.module.constants[c].init] {
                E::Literal(v) => literal(v),
                ref e => panic!("unsupported global constant {e:?}"),
            },
            E::Compose { ty, components } => {
                let v: Vec<_> = components.into_iter().map(|h| self.value(h)).collect();
                match self.module.types[ty].inner {
                    naga::TypeInner::Vector { .. } => {
                        Value::Vector(v.iter().flat_map(Value::components).collect())
                    }
                    naga::TypeInner::Matrix { .. } => {
                        Value::Matrix(v.iter().map(Value::components).collect())
                    }
                    _ => panic!("unsupported composition"),
                }
            }
            E::Splat { size, value } => {
                Value::Vector(vec![self.value(value).scalar(); size as usize])
            }
            E::AccessIndex { base, index } => match self.value(base) {
                Value::Vector(v) => Value::Float(v[index as usize]),
                Value::Matrix(v) => Value::Vector(v[index as usize].clone()),
                _ => panic!("unsupported access"),
            },
            E::Swizzle {
                size,
                vector,
                pattern,
            } => {
                let v = self.value(vector).components();
                Value::Vector(
                    pattern[..size as usize]
                        .iter()
                        .map(|p| v[*p as usize])
                        .collect(),
                )
            }
            E::Unary { op, expr } => {
                let v = self.value(expr);
                match op {
                    U::Negate => v.map(|v| -v),
                    U::LogicalNot => {
                        if let Value::Bool(b) = v {
                            Value::Bool(!b)
                        } else {
                            panic!("not bool")
                        }
                    }
                    _ => panic!("unary {op:?}"),
                }
            }
            E::Binary { op, left, right } => {
                let a = self.value(left);
                let b = self.value(right);
                match op {
                    B::Add => a.zip(&b, |a, b| a + b),
                    B::Subtract => a.zip(&b, |a, b| a - b),
                    B::Multiply => a.zip(&b, |a, b| a * b),
                    B::Divide => a.zip(&b, |a, b| a / b),
                    B::Greater => Value::Bool(a.scalar() > b.scalar()),
                    B::Less => Value::Bool(a.scalar() < b.scalar()),
                    B::LessEqual => Value::Bool(a.scalar() <= b.scalar()),
                    B::Equal => Value::Bool(a.scalar() == b.scalar()),
                    _ => panic!("binary {op:?}"),
                }
            }
            E::Select {
                condition,
                accept,
                reject,
            } => {
                let Value::Bool(condition) = self.value(condition) else {
                    panic!("condition")
                };
                self.value(if condition { accept } else { reject })
            }
            E::As { expr, .. } => self.value(expr),
            E::Math {
                fun,
                arg,
                arg1,
                arg2,
                ..
            } => {
                let a = self.value(arg);
                let b = arg1.map(|h| self.value(h));
                let c = arg2.map(|h| self.value(h));
                match fun {
                    M::Abs => a.map(f32::abs),
                    M::Floor => a.map(f32::floor),
                    M::Fract => a.map(|x| x - x.floor()),
                    M::Atan2 => a.zip(b.as_ref().unwrap(), f32::atan2),
                    M::Step => a.zip(
                        b.as_ref().unwrap(),
                        |edge, x| if x >= edge { 1. } else { 0. },
                    ),
                    M::Length => {
                        Value::Float(a.components().iter().map(|x| x * x).sum::<f32>().sqrt())
                    }
                    M::Min => a.zip(b.as_ref().unwrap(), f32::min),
                    M::Max => a.zip(b.as_ref().unwrap(), f32::max),
                    M::Clamp => a
                        .zip(b.as_ref().unwrap(), f32::max)
                        .zip(c.as_ref().unwrap(), f32::min),
                    M::Sqrt => a.map(f32::sqrt),
                    M::InverseSqrt => a.map(|v| 1. / v.sqrt()),
                    M::Exp => a.map(f32::exp),
                    M::Exp2 => a.map(f32::exp2),
                    M::Pow => a.zip(b.as_ref().unwrap(), f32::powf),
                    M::SmoothStep => a
                        .zip(c.as_ref().unwrap(), |a, x| x - a)
                        .zip(&b.as_ref().unwrap().zip(&a, |b, a| b - a), |x, range| {
                            (x / range).clamp(0., 1.)
                        })
                        .map(|t| t * t * (3. - 2. * t)),
                    M::Mix => a.zip(c.as_ref().unwrap(), |a, c| a * (1. - c)).zip(
                        &b.as_ref().unwrap().zip(c.as_ref().unwrap(), |b, c| b * c),
                        |a, b| a + b,
                    ),
                    M::Dot => Value::Float(
                        a.zip(b.as_ref().unwrap(), |a, b| a * b)
                            .components()
                            .iter()
                            .sum(),
                    ),
                    M::Normalize => {
                        let v = a.components();
                        let length = v.iter().map(|v| v * v).sum::<f32>().sqrt();
                        a.map(|v| v / length)
                    }
                    M::Cross => {
                        let a = a.components();
                        let b = b.unwrap().components();
                        Value::Vector(vec![
                            a[1] * b[2] - a[2] * b[1],
                            a[2] * b[0] - a[0] * b[2],
                            a[0] * b[1] - a[1] * b[0],
                        ])
                    }
                    _ => panic!("unsupported pure math {fun:?}"),
                }
            }
            other => panic!("unsupported pure expression {other:?}"),
        };
        self.cache[h.index()] = Some(v.clone());
        v
    }
}
fn literal(l: L) -> Value {
    match l {
        L::F32(v) => Value::Float(v),
        L::F64(v) | L::AbstractFloat(v) => Value::Float(v as f32),
        L::Bool(v) => Value::Bool(v),
        L::U32(v) => Value::Float(v as f32),
        L::I32(v) => Value::Float(v as f32),
        _ => panic!("unsupported literal {l:?}"),
    }
}
