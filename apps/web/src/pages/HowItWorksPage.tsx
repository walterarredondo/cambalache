import React from "react";
import { Link } from "react-router-dom";
import { HowItWorksAnimation } from "../components/HowItWorksAnimation";
import { useApp } from "../context/AppContext";

export function HowItWorksPage(): React.ReactElement {
  const { user } = useApp();
  return (
    <div className="page-stack" style={{ maxWidth: 900, margin: "0 auto" }}>
      <section className="page-header">
        <h1>Cómo funciona un trato</h1>
        <p className="lead">
          Un recorrido de un minuto: desde el acuerdo hasta que el dinero llega, o vuelve, sin
          intermediarios.
        </p>
      </section>

      <HowItWorksAnimation />

      <section className="card">
        <h2>Lo importante</h2>
        <ul className="promise-list promise-list-dark">
          <li>Cambalache nunca guarda ni mueve tu dinero: queda en una caja fuerte pública de la red.</li>
          <li>Nadie tiene la llave completa hasta que el Verificador dice que sí.</li>
          <li>Si dice que no, o no responde a tiempo, cada quien recupera el 100 % de lo suyo.</li>
          <li>Con tu archivo de respaldo puedes recuperar tu depósito aunque Cambalache desaparezca.</li>
        </ul>
        <div className="button-row" style={{ marginTop: "1rem" }}>
          <Link to={user ? "/tratos/nuevo" : "/ingresar"} className="btn btn-primary">
            {user ? "Crear un trato" : "Empezar"}
          </Link>
        </div>
      </section>
    </div>
  );
}
